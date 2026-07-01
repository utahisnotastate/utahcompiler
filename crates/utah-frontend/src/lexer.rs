#[derive(Debug, Clone, PartialEq)]
pub enum Token {
    Fn,
    Let,
    Return,
    If,
    Else,
    While,
    For,
    True,
    False,
    Import,
    Tensor,
    Parallel,
    Unsafe,
    Verify,
    Ident(String),
    IntLit(i64),
    FloatLit(f64),
    StringLit(String),
    LParen,
    RParen,
    LBrace,
    RBrace,
    LBracket,
    RBracket,
    Comma,
    Colon,
    Semicolon,
    Arrow,
    Eq,
    EqEq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    And,
    Or,
    Not,
    Dot,
    Eof,
}

pub struct Lexer<'a> {
    source: &'a str,
    chars: std::iter::Peekable<std::str::CharIndices<'a>>,
}

impl<'a> Lexer<'a> {
    pub fn new(source: &'a str) -> Self {
        Self {
            source,
            chars: source.char_indices().peekable(),
        }
    }

    pub fn tokenize(mut self) -> Result<Vec<(usize, Token)>, String> {
        let mut tokens = Vec::new();
        loop {
            let (pos, tok) = self.next_token()?;
            let is_eof = matches!(tok, Token::Eof);
            tokens.push((pos, tok));
            if is_eof {
                break;
            }
        }
        Ok(tokens)
    }

    fn next_token(&mut self) -> Result<(usize, Token), String> {
        self.skip_whitespace_and_comments();
        let Some((pos, ch)) = self.peek_char() else {
            return Ok((self.source.len(), Token::Eof));
        };

        let tok = match ch {
            '(' => {
                self.bump();
                Token::LParen
            }
            ')' => {
                self.bump();
                Token::RParen
            }
            '{' => {
                self.bump();
                Token::LBrace
            }
            '}' => {
                self.bump();
                Token::RBrace
            }
            '[' => {
                self.bump();
                Token::LBracket
            }
            ']' => {
                self.bump();
                Token::RBracket
            }
            ',' => {
                self.bump();
                Token::Comma
            }
            ':' => {
                self.bump();
                Token::Colon
            }
            ';' => {
                self.bump();
                Token::Semicolon
            }
            '+' => {
                self.bump();
                Token::Plus
            }
            '-' => {
                self.bump();
                if self.peek_char().map(|(_, c)| c) == Some('>') {
                    self.bump();
                    Token::Arrow
                } else {
                    Token::Minus
                }
            }
            '*' => {
                self.bump();
                Token::Star
            }
            '/' => {
                self.bump();
                Token::Slash
            }
            '%' => {
                self.bump();
                Token::Percent
            }
            '=' => {
                self.bump();
                if self.peek_char().map(|(_, c)| c) == Some('=') {
                    self.bump();
                    Token::EqEq
                } else {
                    Token::Eq
                }
            }
            '!' => {
                self.bump();
                if self.peek_char().map(|(_, c)| c) == Some('=') {
                    self.bump();
                    Token::Ne
                } else {
                    Token::Not
                }
            }
            '<' => {
                self.bump();
                if self.peek_char().map(|(_, c)| c) == Some('=') {
                    self.bump();
                    Token::Le
                } else {
                    Token::Lt
                }
            }
            '>' => {
                self.bump();
                if self.peek_char().map(|(_, c)| c) == Some('=') {
                    self.bump();
                    Token::Gt
                } else {
                    Token::Gt
                }
            }
            '&' => {
                self.bump();
                if self.peek_char().map(|(_, c)| c) == Some('&') {
                    self.bump();
                    Token::And
                } else {
                    return Err(format!("unexpected '&' at {pos}"));
                }
            }
            '|' => {
                self.bump();
                if self.peek_char().map(|(_, c)| c) == Some('|') {
                    self.bump();
                    Token::Or
                } else {
                    return Err(format!("unexpected '|' at {pos}"));
                }
            }
            '.' => {
                self.bump();
                Token::Dot
            }
            '"' => self.read_string()?,
            c if c.is_ascii_digit() => self.read_number()?,
            c if c.is_ascii_alphabetic() || c == '_' => self.read_ident()?,
            _ => return Err(format!("unexpected character '{ch}' at {pos}")),
        };
        Ok((pos, tok))
    }

    fn read_ident(&mut self) -> Result<Token, String> {
        let start = self.bump().unwrap().0;
        while matches!(self.peek_char(), Some((_, c)) if c.is_ascii_alphanumeric() || c == '_') {
            self.bump();
        }
        let end = self.peek_char().map(|(i, _)| i).unwrap_or(self.source.len());
        let text = &self.source[start..end];
        Ok(match text {
            "fn" => Token::Fn,
            "let" => Token::Let,
            "return" => Token::Return,
            "if" => Token::If,
            "else" => Token::Else,
            "while" => Token::While,
            "for" => Token::For,
            "true" => Token::True,
            "false" => Token::False,
            "import" => Token::Import,
            "tensor" => Token::Tensor,
            "parallel" => Token::Parallel,
            "unsafe" => Token::Unsafe,
            "verify" => Token::Verify,
            _ => Token::Ident(text.to_string()),
        })
    }

    fn read_number(&mut self) -> Result<Token, String> {
        let start = self.bump().unwrap().0;
        let mut is_float = false;
        while matches!(self.peek_char(), Some((_, c)) if c.is_ascii_digit()) {
            self.bump();
        }
        if self.peek_char().map(|(_, c)| c) == Some('.') {
            is_float = true;
            self.bump();
            while matches!(self.peek_char(), Some((_, c)) if c.is_ascii_digit()) {
                self.bump();
            }
        }
        let end = self.peek_char().map(|(i, _)| i).unwrap_or(self.source.len());
        let text = &self.source[start..end];
        if is_float {
            Ok(Token::FloatLit(text.parse::<f64>().map_err(|e: std::num::ParseFloatError| e.to_string())?))
        } else {
            Ok(Token::IntLit(text.parse::<i64>().map_err(|e: std::num::ParseIntError| e.to_string())?))
        }
    }

    fn read_string(&mut self) -> Result<Token, String> {
        self.bump(); // opening quote
        let mut s = String::new();
        loop {
            let Some((_, ch)) = self.bump() else {
                return Err("unterminated string".into());
            };
            match ch {
                '"' => break,
                '\\' => {
                    let esc = self.bump().ok_or("unterminated escape")?.1;
                    s.push(match esc {
                        'n' => '\n',
                        't' => '\t',
                        '"' => '"',
                        '\\' => '\\',
                        other => other,
                    });
                }
                other => s.push(other),
            }
        }
        Ok(Token::StringLit(s))
    }

    fn skip_whitespace_and_comments(&mut self) {
        loop {
            while matches!(self.peek_char(), Some((_, c)) if c.is_whitespace()) {
                self.bump();
            }
            if self.peek_char().map(|(_, c)| c) == Some('/') {
                let saved = self.chars.clone();
                self.bump();
                if self.peek_char().map(|(_, c)| c) == Some('/') {
                    while matches!(self.peek_char(), Some((_, c)) if c != '\n') {
                        self.bump();
                    }
                } else {
                    self.chars = saved;
                    break;
                }
            } else {
                break;
            }
        }
    }

    fn peek_char(&mut self) -> Option<(usize, char)> {
        self.chars.peek().copied()
    }

    fn bump(&mut self) -> Option<(usize, char)> {
        self.chars.next()
    }
}
