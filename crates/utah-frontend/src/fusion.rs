//! Cross-language bridges — C, Python, Rust → unified Utah AST.

use crate::ast::*;
use crate::diagnostics::Diagnostic;
use regex::Regex;

pub fn parse_c(source: &str) -> Result<Program, Vec<Diagnostic>> {
    let mut functions = Vec::new();
    let func_re = Regex::new(
        r"(?s)(\w+)\s+(\w+)\s*\(([^)]*)\)\s*\{([^{}]*(?:\{[^{}]*\}[^{}]*)*)\}",
    )
    .unwrap();

    for cap in func_re.captures_iter(source) {
        let ret = map_c_type(cap.get(1).unwrap().as_str());
        let name = cap.get(2).unwrap().as_str().to_string();
        let params_str = cap.get(3).unwrap().as_str();
        let body_str = cap.get(4).unwrap().as_str();

        let params = parse_c_params(params_str);
        let body = parse_c_body(body_str)?;

        functions.push(FunctionDecl {
            name,
            params,
            ret,
            body,
            attrs: vec!["from_c".into()],
        });
    }

    if functions.is_empty() {
        return Err(vec![Diagnostic::error("no C functions found")]);
    }
    Ok(Program {
        functions,
        imports: vec![],
    })
}

pub fn parse_python(source: &str) -> Result<Program, Vec<Diagnostic>> {
    let mut functions = Vec::new();
    let mut current: Option<(String, Vec<Param>, Vec<Stmt>)> = None;
    let mut indent_stack: Vec<usize> = Vec::new();

    for line in source.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }

        if trimmed.starts_with("def ") {
            if let Some((name, params, body)) = current.take() {
                functions.push(FunctionDecl {
                    name,
                    params,
                    ret: TypeExpr::Named("i64".into()),
                    body,
                    attrs: vec!["from_python".into()],
                });
            }
            let sig = trimmed.trim_start_matches("def ").trim_end_matches(':');
            let (name, params) = parse_py_sig(sig)?;
            current = Some((name, params, Vec::new()));
            indent_stack.clear();
            continue;
        }

        if let Some((_, _, ref mut body)) = current {
            if trimmed.starts_with("return ") {
                let expr_str = trimmed.trim_start_matches("return ").trim_end_matches(';');
                body.push(Stmt::Return(Some(parse_py_expr(expr_str)?)));
            } else if let Some(eq) = trimmed.find('=') {
                let name = trimmed[..eq].trim().to_string();
                let val = parse_py_expr(trimmed[eq + 1..].trim().trim_end_matches(';'))?;
                body.push(Stmt::Let {
                    name,
                    ty: None,
                    value: val,
                });
            } else if trimmed.starts_with("if ") {
                body.push(parse_py_if(trimmed)?);
            }
        }
    }

    if let Some((name, params, body)) = current {
        functions.push(FunctionDecl {
            name,
            params,
            ret: TypeExpr::Named("i64".into()),
            body,
            attrs: vec!["from_python".into()],
        });
    }

    if functions.is_empty() {
        return Err(vec![Diagnostic::error("no Python functions found")]);
    }
    Ok(Program {
        functions,
        imports: vec![],
    })
}

pub fn parse_rust(source: &str) -> Result<Program, Vec<Diagnostic>> {
    let mut functions = Vec::new();
    let func_re = Regex::new(
        r"fn\s+(\w+)\s*\(([^)]*)\)\s*(?:->\s*([\w]+))?\s*\{([^}]*)\}",
    )
    .unwrap();

    for cap in func_re.captures_iter(source) {
        let name = cap.get(1).unwrap().as_str().to_string();
        let params_str = cap.get(2).unwrap().as_str();
        let ret = cap
            .get(3)
            .map(|m| TypeExpr::Named(m.as_str().into()))
            .unwrap_or(TypeExpr::Named("i64".into()));
        let body_str = cap.get(4).unwrap().as_str();

        let params = parse_rust_params(params_str);
        let body = parse_rust_body(body_str)?;

        functions.push(FunctionDecl {
            name,
            params,
            ret,
            body,
            attrs: vec!["from_rust".into()],
        });
    }

    if functions.is_empty() {
        return Err(vec![Diagnostic::error("no Rust functions found")]);
    }
    Ok(Program {
        functions,
        imports: vec![],
    })
}

fn map_c_type(t: &str) -> TypeExpr {
    match t {
        "void" => TypeExpr::Named("void".into()),
        "int" | "long" | "int64_t" => TypeExpr::Named("i64".into()),
        "bool" => TypeExpr::Named("bool".into()),
        _ => TypeExpr::Named("i64".into()),
    }
}

fn parse_c_params(s: &str) -> Vec<Param> {
    if s.trim().is_empty() {
        return vec![];
    }
    s.split(',')
        .filter_map(|p| {
            let parts: Vec<&str> = p.trim().split_whitespace().collect();
            if parts.len() >= 2 {
                Some(Param {
                    name: parts[1].trim_matches('*').to_string(),
                    ty: map_c_type(parts[0]),
                })
            } else {
                None
            }
        })
        .collect()
}

fn parse_c_body(s: &str) -> Result<Vec<Stmt>, Vec<Diagnostic>> {
    let mut stmts = Vec::new();
    for line in s.lines() {
        let t = line.trim().trim_end_matches(';');
        if t.is_empty() {
            continue;
        }
        if t.starts_with("return ") {
            stmts.push(Stmt::Return(Some(parse_c_expr(t.trim_start_matches("return "))?)));
        } else if let Some(eq) = t.find('=') {
            let name = t[..eq].trim().trim_start_matches("int ").trim_start_matches("long ");
            let val = parse_c_expr(t[eq + 1..].trim())?;
            stmts.push(Stmt::Let {
                name: name.to_string(),
                ty: Some(TypeExpr::Named("i64".into())),
                value: val,
            });
        } else if t.starts_with("if ") {
            stmts.push(parse_c_if(t)?);
        }
    }
    Ok(stmts)
}

fn parse_c_if(s: &str) -> Result<Stmt, Vec<Diagnostic>> {
    let inner = s.trim_start_matches("if").trim().trim_start_matches('(');
    let cond_end = inner.find(')').ok_or_else(|| vec![Diagnostic::error("bad if")])?;
    let cond = parse_c_expr(inner[..cond_end].trim())?;
    let rest = inner[cond_end + 1..].trim();
    let then_body = if rest.starts_with('{') {
        let body = rest.trim_start_matches('{').trim_end_matches('}');
        parse_c_body(body)?
    } else {
        vec![]
    };
    Ok(Stmt::If {
        cond,
        then_body,
        else_body: None,
    })
}

fn parse_c_expr(s: &str) -> Result<Expr, Vec<Diagnostic>> {
    parse_expr_generic(s)
}

fn parse_py_sig(s: &str) -> Result<(String, Vec<Param>), Vec<Diagnostic>> {
    let (name, rest) = s.split_once('(').ok_or_else(|| vec![Diagnostic::error("bad def")])?;
    let params_str = rest.trim_end_matches(')').trim();
    let params = if params_str.is_empty() {
        vec![]
    } else {
        params_str
            .split(',')
            .map(|p| Param {
                name: p.trim().to_string(),
                ty: TypeExpr::Named("i64".into()),
            })
            .collect()
    };
    Ok((name.trim().to_string(), params))
}

fn parse_py_expr(s: &str) -> Result<Expr, Vec<Diagnostic>> {
    parse_expr_generic(s)
}

fn parse_py_if(s: &str) -> Result<Stmt, Vec<Diagnostic>> {
    let inner = s.trim_start_matches("if ").trim_end_matches(':');
    Ok(Stmt::If {
        cond: parse_py_expr(inner)?,
        then_body: vec![],
        else_body: None,
    })
}

fn parse_rust_params(s: &str) -> Vec<Param> {
    if s.trim().is_empty() {
        return vec![];
    }
    s.split(',')
        .filter_map(|p| {
            let p = p.trim();
            if let Some((name, ty)) = p.split_once(':') {
                Some(Param {
                    name: name.trim().to_string(),
                    ty: TypeExpr::Named(ty.trim().to_string()),
                })
            } else {
                None
            }
        })
        .collect()
}

fn parse_rust_body(s: &str) -> Result<Vec<Stmt>, Vec<Diagnostic>> {
    let mut stmts = Vec::new();
    for line in s.lines() {
        let t = line.trim().trim_end_matches(';');
        if t.is_empty() {
            continue;
        }
        if t.starts_with("return ") {
            stmts.push(Stmt::Return(Some(parse_expr_generic(
                t.trim_start_matches("return "),
            )?)));
        } else if let Some(eq) = t.find('=') {
            if t.contains("==") {
                continue;
            }
            let name = t[..eq].trim().trim_start_matches("let ").trim();
            let val = parse_expr_generic(t[eq + 1..].trim())?;
            stmts.push(Stmt::Let {
                name: name.to_string(),
                ty: None,
                value: val,
            });
        }
    }
    Ok(stmts)
}

fn parse_expr_generic(s: &str) -> Result<Expr, Vec<Diagnostic>> {
    let s = s.trim();
    if let Ok(n) = s.parse::<i64>() {
        return Ok(Expr::IntLit(n));
    }
    if s.parse::<i64>().is_err() && s.chars().all(|c| c.is_ascii_digit()) {
        return Ok(Expr::IntLit(0));
    }

    for op in ["<=", ">=", "==", "!=", "<", ">", "+", "-", "*", "/"] {
        if let Some(idx) = s.rfind(op) {
            let lhs = parse_expr_generic(s[..idx].trim())?;
            let rhs = parse_expr_generic(s[idx + op.len()..].trim())?;
            let bin_op = match op {
                "+" => BinOp::Add,
                "-" => BinOp::Sub,
                "*" => BinOp::Mul,
                "/" => BinOp::Div,
                "<" => BinOp::Lt,
                "<=" => BinOp::Le,
                ">" => BinOp::Gt,
                ">=" => BinOp::Ge,
                "==" => BinOp::Eq,
                "!=" => BinOp::Ne,
                _ => BinOp::Add,
            };
            return Ok(Expr::Binary {
                op: bin_op,
                lhs: Box::new(lhs),
                rhs: Box::new(rhs),
            });
        }
    }

    if s.contains('(') {
        let name = s[..s.find('(').unwrap()].trim();
        let args_str = s[s.find('(').unwrap() + 1..].trim_end_matches(')');
        let args = if args_str.trim().is_empty() {
            vec![]
        } else {
            args_str
                .split(',')
                .map(|a| parse_expr_generic(a.trim()))
                .collect::<Result<Vec<_>, _>>()?
        };
        return Ok(Expr::Call {
            callee: name.to_string(),
            args,
        });
    }

    Ok(Expr::Ident(s.to_string()))
}
