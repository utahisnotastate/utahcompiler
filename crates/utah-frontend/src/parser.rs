use crate::ast::*;
use crate::diagnostics::Diagnostic;
use crate::lexer::{Lexer, Token};

pub fn parse_program(source: &str) -> Result<Program, Vec<Diagnostic>> {
    let tokens = Lexer::new(source)
        .tokenize()
        .map_err(|e| vec![Diagnostic::error(e)])?;
    let mut parser = Parser { tokens, pos: 0 };
    parser.parse_program()
}

struct Parser {
    tokens: Vec<(usize, Token)>,
    pos: usize,
}

impl Parser {
    fn parse_program(&mut self) -> Result<Program, Vec<Diagnostic>> {
        let mut functions = Vec::new();
        let mut imports = Vec::new();

        while !self.is_at_end() {
            match self.peek() {
                Token::Import => {
                    self.advance();
                    if let Token::StringLit(s) = self.advance().clone() {
                        imports.push(s);
                    } else {
                        return Err(vec![Diagnostic::error("expected import path string")]);
                    }
                    self.expect_semi()?;
                }
                Token::Fn => functions.push(self.parse_function()?),
                other => {
                    return Err(vec![Diagnostic::error(format!(
                        "unexpected token at top level: {other:?}"
                    ))]);
                }
            }
        }

        Ok(Program { functions, imports })
    }

    fn parse_function(&mut self) -> Result<FunctionDecl, Vec<Diagnostic>> {
        self.expect(Token::Fn)?;
        let name = self.expect_ident()?;
        let mut attrs = Vec::new();

        while matches!(self.peek(), Token::Parallel | Token::Tensor | Token::Verify | Token::Unsafe) {
            attrs.push(format!("{:?}", self.advance()));
        }

        self.expect(Token::LParen)?;
        let mut params = Vec::new();
        if !matches!(self.peek(), Token::RParen) {
            loop {
                let pname = self.expect_ident()?;
                self.expect(Token::Colon)?;
                let ty = self.parse_type()?;
                params.push(Param { name: pname, ty });
                if matches!(self.peek(), Token::Comma) {
                    self.advance();
                } else {
                    break;
                }
            }
        }
        self.expect(Token::RParen)?;
        self.expect(Token::Arrow)?;
        let ret = self.parse_type()?;
        self.expect(Token::LBrace)?;
        let body = self.parse_block()?;
        self.expect(Token::RBrace)?;

        Ok(FunctionDecl {
            name,
            params,
            ret,
            body,
            attrs,
        })
    }

    fn parse_block(&mut self) -> Result<Vec<Stmt>, Vec<Diagnostic>> {
        let mut stmts = Vec::new();
        while !matches!(self.peek(), Token::RBrace | Token::Eof) {
            stmts.push(self.parse_stmt()?);
        }
        Ok(stmts)
    }

    fn parse_stmt(&mut self) -> Result<Stmt, Vec<Diagnostic>> {
        match self.peek().clone() {
            Token::Let => {
                self.advance();
                let name = self.expect_ident()?;
                let ty = if matches!(self.peek(), Token::Colon) {
                    self.advance();
                    Some(self.parse_type()?)
                } else {
                    None
                };
                self.expect(Token::Eq)?;
                let value = self.parse_expr()?;
                self.expect_semi()?;
                Ok(Stmt::Let { name, ty, value })
            }
            Token::Return => {
                self.advance();
                let val = if matches!(self.peek(), Token::Semicolon) {
                    None
                } else {
                    Some(self.parse_expr()?)
                };
                self.expect_semi()?;
                Ok(Stmt::Return(val))
            }
            Token::If => {
                self.advance();
                self.expect(Token::LParen)?;
                let cond = self.parse_expr()?;
                self.expect(Token::RParen)?;
                self.expect(Token::LBrace)?;
                let then_body = self.parse_block()?;
                self.expect(Token::RBrace)?;
                let else_body = if matches!(self.peek(), Token::Else) {
                    self.advance();
                    self.expect(Token::LBrace)?;
                    let body = self.parse_block()?;
                    self.expect(Token::RBrace)?;
                    Some(body)
                } else {
                    None
                };
                Ok(Stmt::If {
                    cond,
                    then_body,
                    else_body,
                })
            }
            Token::While => {
                self.advance();
                self.expect(Token::LParen)?;
                let cond = self.parse_expr()?;
                self.expect(Token::RParen)?;
                self.expect(Token::LBrace)?;
                let body = self.parse_block()?;
                self.expect(Token::RBrace)?;
                Ok(Stmt::While { cond, body })
            }
            Token::LBrace => {
                self.advance();
                let body = self.parse_block()?;
                self.expect(Token::RBrace)?;
                Ok(Stmt::Block(body))
            }
            _ => {
                let expr = self.parse_expr()?;
                self.expect_semi()?;
                Ok(Stmt::Expr(expr))
            }
        }
    }

    fn parse_expr(&mut self) -> Result<Expr, Vec<Diagnostic>> {
        self.parse_or()
    }

    fn parse_or(&mut self) -> Result<Expr, Vec<Diagnostic>> {
        let mut lhs = self.parse_and()?;
        while matches!(self.peek(), Token::Or) {
            self.advance();
            let rhs = self.parse_and()?;
            lhs = Expr::Binary {
                op: BinOp::Or,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            };
        }
        Ok(lhs)
    }

    fn parse_and(&mut self) -> Result<Expr, Vec<Diagnostic>> {
        let mut lhs = self.parse_equality()?;
        while matches!(self.peek(), Token::And) {
            self.advance();
            let rhs = self.parse_equality()?;
            lhs = Expr::Binary {
                op: BinOp::And,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            };
        }
        Ok(lhs)
    }

    fn parse_equality(&mut self) -> Result<Expr, Vec<Diagnostic>> {
        let mut lhs = self.parse_comparison()?;
        loop {
            let op = match self.peek() {
                Token::EqEq => BinOp::Eq,
                Token::Ne => BinOp::Ne,
                _ => break,
            };
            self.advance();
            let rhs = self.parse_comparison()?;
            lhs = Expr::Binary {
                op,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            };
        }
        Ok(lhs)
    }

    fn parse_comparison(&mut self) -> Result<Expr, Vec<Diagnostic>> {
        let mut lhs = self.parse_additive()?;
        loop {
            let op = match self.peek() {
                Token::Lt => BinOp::Lt,
                Token::Le => BinOp::Le,
                Token::Gt => BinOp::Gt,
                Token::Ge => BinOp::Ge,
                _ => break,
            };
            self.advance();
            let rhs = self.parse_additive()?;
            lhs = Expr::Binary {
                op,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            };
        }
        Ok(lhs)
    }

    fn parse_additive(&mut self) -> Result<Expr, Vec<Diagnostic>> {
        let mut lhs = self.parse_multiplicative()?;
        loop {
            let op = match self.peek() {
                Token::Plus => BinOp::Add,
                Token::Minus => BinOp::Sub,
                _ => break,
            };
            self.advance();
            let rhs = self.parse_multiplicative()?;
            lhs = Expr::Binary {
                op,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            };
        }
        Ok(lhs)
    }

    fn parse_multiplicative(&mut self) -> Result<Expr, Vec<Diagnostic>> {
        let mut lhs = self.parse_unary()?;
        loop {
            let op = match self.peek() {
                Token::Star => BinOp::Mul,
                Token::Slash => BinOp::Div,
                Token::Percent => BinOp::Mod,
                _ => break,
            };
            self.advance();
            let rhs = self.parse_unary()?;
            lhs = Expr::Binary {
                op,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            };
        }
        Ok(lhs)
    }

    fn parse_unary(&mut self) -> Result<Expr, Vec<Diagnostic>> {
        match self.peek().clone() {
            Token::Minus => {
                self.advance();
                Ok(Expr::Unary {
                    op: UnOp::Neg,
                    expr: Box::new(self.parse_unary()?),
                })
            }
            Token::Not => {
                self.advance();
                Ok(Expr::Unary {
                    op: UnOp::Not,
                    expr: Box::new(self.parse_unary()?),
                })
            }
            _ => self.parse_postfix(),
        }
    }

    fn parse_postfix(&mut self) -> Result<Expr, Vec<Diagnostic>> {
        let mut expr = self.parse_primary()?;
        loop {
            match self.peek().clone() {
                Token::LParen => {
                    self.advance();
                    let mut args = Vec::new();
                    if !matches!(self.peek(), Token::RParen) {
                        loop {
                            args.push(self.parse_expr()?);
                            if matches!(self.peek(), Token::Comma) {
                                self.advance();
                            } else {
                                break;
                            }
                        }
                    }
                    self.expect(Token::RParen)?;
                    if let Expr::Ident(callee) = expr {
                        expr = Expr::Call { callee, args };
                    } else {
                        return Err(vec![Diagnostic::error("call on non-identifier")]);
                    }
                }
                Token::LBracket => {
                    self.advance();
                    let index = self.parse_expr()?;
                    self.expect(Token::RBracket)?;
                    expr = Expr::Index {
                        base: Box::new(expr),
                        index: Box::new(index),
                    };
                }
                _ => break,
            }
        }
        Ok(expr)
    }

    fn parse_primary(&mut self) -> Result<Expr, Vec<Diagnostic>> {
        match self.advance().clone() {
            Token::IntLit(n) => Ok(Expr::IntLit(n)),
            Token::FloatLit(n) => Ok(Expr::FloatLit(n)),
            Token::True => Ok(Expr::BoolLit(true)),
            Token::False => Ok(Expr::BoolLit(false)),
            Token::StringLit(s) => Ok(Expr::StringLit(s)),
            Token::Ident(name) => Ok(Expr::Ident(name)),
            Token::LParen => {
                let e = self.parse_expr()?;
                self.expect(Token::RParen)?;
                Ok(e)
            }
            tok => Err(vec![Diagnostic::error(format!("unexpected token in expression: {tok:?}"))]),
        }
    }

    fn parse_type(&mut self) -> Result<TypeExpr, Vec<Diagnostic>> {
        if matches!(self.peek(), Token::Star) {
            self.advance();
            let inner = self.parse_type()?;
            return Ok(TypeExpr::Ptr(Box::new(inner)));
        }
        if matches!(self.peek(), Token::Tensor) {
            self.advance();
            self.expect(Token::Lt)?;
            let element = self.parse_type()?;
            self.expect(Token::Gt)?;
            let mut shape = Vec::new();
            if matches!(self.peek(), Token::LBracket) {
                self.advance();
                while !matches!(self.peek(), Token::RBracket) {
                    if let Token::IntLit(n) = self.advance().clone() {
                        shape.push(n as u64);
                    }
                    if matches!(self.peek(), Token::Comma) {
                        self.advance();
                    }
                }
                self.expect(Token::RBracket)?;
            }
            return Ok(TypeExpr::Tensor {
                element: Box::new(element),
                shape,
            });
        }
        let name = self.expect_ident()?;
        Ok(TypeExpr::Named(name))
    }

    fn expect(&mut self, tok: Token) -> Result<(), Vec<Diagnostic>> {
        if tokens_equal(self.peek(), &tok) {
            self.advance();
            Ok(())
        } else {
            Err(vec![Diagnostic::error(format!(
                "expected {:?}, found {:?}",
                tok,
                self.peek()
            ))])
        }
    }

    fn expect_semi(&mut self) -> Result<(), Vec<Diagnostic>> {
        if matches!(self.peek(), Token::Semicolon) {
            self.advance();
        }
        Ok(())
    }

    fn expect_ident(&mut self) -> Result<String, Vec<Diagnostic>> {
        if let Token::Ident(s) = self.advance().clone() {
            Ok(s)
        } else {
            Err(vec![Diagnostic::error("expected identifier")])
        }
    }

    fn peek(&self) -> &Token {
        self.tokens.get(self.pos).map(|(_, t)| t).unwrap_or(&Token::Eof)
    }

    fn advance(&mut self) -> &Token {
        let tok = self.peek();
        if !matches!(tok, Token::Eof) {
            self.pos += 1;
        }
        self.tokens.get(self.pos - 1).map(|(_, t)| t).unwrap_or(&Token::Eof)
    }

    fn is_at_end(&self) -> bool {
        matches!(self.peek(), Token::Eof)
    }
}

fn tokens_equal(a: &Token, b: &Token) -> bool {
    match (a, b) {
        (Token::Ident(x), Token::Ident(y)) => x == y,
        (Token::IntLit(x), Token::IntLit(y)) => x == y,
        (Token::FloatLit(x), Token::FloatLit(y)) => x == y,
        (Token::StringLit(x), Token::StringLit(y)) => x == y,
        _ => std::mem::discriminant(a) == std::mem::discriminant(b),
    }
}
