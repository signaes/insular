//! Lexer for `insular` template expressions.

mod error;
mod scan;

#[cfg(test)]
mod tests;

use crate::expr::token::Token;

pub use self::error::LexError;

/// Lex an expression string into a sequence of tokens.
pub fn lex(input: &str) -> Result<Vec<Token>, LexError> {
    Lexer::new(input).lex()
}

struct Lexer<'a> {
    input: &'a str,
    pos: usize,
    tokens: Vec<Token>,
}

impl<'a> Lexer<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            input,
            pos: 0,
            tokens: Vec::new(),
        }
    }

    fn lex(mut self) -> Result<Vec<Token>, LexError> {
        while let Some(ch) = self.peek() {
            match ch {
                ' ' | '\t' | '\n' | '\r' => self.advance(),
                '!' => {
                    self.advance();

                    if self.peek() == Some('=') {
                        self.advance();
                        self.push(Token::Ne);
                    } else {
                        self.push(Token::Bang);
                    }
                }
                '|' => {
                    self.advance();
                    self.expect('|')?;
                    self.push(Token::Or);
                }
                '&' => {
                    self.advance();
                    self.expect('&')?;
                    self.push(Token::And);
                }
                '=' => {
                    self.advance();
                    self.expect('=')?;
                    self.push(Token::Eq);
                }
                '<' => {
                    self.advance();

                    if self.peek() == Some('=') {
                        self.advance();
                        self.push(Token::Le);
                    } else {
                        self.push(Token::Lt);
                    }
                }
                '>' => {
                    self.advance();

                    if self.peek() == Some('=') {
                        self.advance();
                        self.push(Token::Ge);
                    } else {
                        self.push(Token::Gt);
                    }
                }
                '?' => {
                    self.advance();

                    if self.peek() == Some('?') {
                        self.advance();
                        self.push(Token::Coalesce);
                    } else {
                        self.push(Token::Question);
                    }
                }
                ':' => {
                    self.advance();
                    self.push(Token::Colon);
                }
                '{' => {
                    self.advance();
                    self.push(Token::LBrace);
                }
                '}' => {
                    self.advance();
                    self.push(Token::RBrace);
                }
                '.' => {
                    self.advance();
                    self.push(Token::Dot);
                }
                '(' => {
                    self.advance();
                    self.push(Token::LParen);
                }
                ')' => {
                    self.advance();
                    self.push(Token::RParen);
                }
                '[' => {
                    self.advance();
                    self.push(Token::LBracket);
                }
                ']' => {
                    self.advance();
                    self.push(Token::RBracket);
                }
                ',' => {
                    self.advance();
                    self.push(Token::Comma);
                }
                '"' | '\'' => self.read_string(ch)?,
                '0'..='9' => self.read_number()?,
                'a'..='z' | 'A'..='Z' | '_' => self.read_ident(),
                _ => {
                    return Err(LexError::UnexpectedCharacter {
                        position: self.pos,
                        character: ch,
                    });
                }
            }
        }

        self.push(Token::Eof);
        Ok(self.tokens)
    }

    fn expect(&mut self, expected: char) -> Result<(), LexError> {
        match self.peek() {
            Some(ch) if ch == expected => {
                self.advance();
                Ok(())
            }
            _ => Err(LexError::UnexpectedCharacter {
                position: self.pos,
                character: self.peek().unwrap_or('\0'),
            }),
        }
    }

    fn push(&mut self, token: Token) {
        self.tokens.push(token);
    }

    fn peek(&self) -> Option<char> {
        self.input[self.pos..].chars().next()
    }

    fn advance(&mut self) {
        if let Some(ch) = self.peek() {
            self.pos += ch.len_utf8();
        }
    }
}
