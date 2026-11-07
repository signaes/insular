//! Salt recursive-descent parser.

use crate::template::salt::ast::{SaltAction, SaltArg, SaltBinding, ScopeKind};
use crate::template::salt::token::Token;

/// A parse error with a token position.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    /// Token index where the error occurred.
    pub position: usize,

    /// Human-readable message.
    pub message: String,
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} at token {}", self.message, self.position)
    }
}

/// Parse a Salt binding from an attribute name such as
/// `@click.prevent-default[esc]`.
pub fn parse_binding(source: &str) -> Result<SaltBinding, ParseError> {
    let tokens = crate::template::salt::lexer::lex(source).map_err(|err| ParseError {
        position: 0,
        message: err.to_string(),
    })?;
    let mut parser = Parser::new(&tokens);
    parser.binding()
}

/// Parse a Salt action from an attribute value such as
/// `toggle('.menu', 'open')`.
pub fn parse_action(source: &str) -> Result<SaltAction, ParseError> {
    let tokens = crate::template::salt::lexer::lex(source).map_err(|err| ParseError {
        position: 0,
        message: err.to_string(),
    })?;
    let mut parser = Parser::new(&tokens);
    let action = parser.action()?;
    parser.expect(Token::Eof)?;
    Ok(action)
}

struct Parser<'a> {
    tokens: &'a [Token],
    pos: usize,
}

impl<'a> Parser<'a> {
    fn new(tokens: &'a [Token]) -> Self {
        Self { tokens, pos: 0 }
    }

    fn peek(&self) -> Token {
        self.tokens.get(self.pos).cloned().unwrap_or(Token::Eof)
    }

    fn advance(&mut self) -> Token {
        let token = self.peek();
        if self.pos < self.tokens.len() {
            self.pos += 1;
        }
        token
    }

    fn expect(&mut self, expected: Token) -> Result<(), ParseError> {
        let token = self.advance();
        if std::mem::discriminant(&token) == std::mem::discriminant(&expected) {
            Ok(())
        } else {
            Err(self.error(format!("expected `{expected:?}`, found `{token:?}`")))
        }
    }

    fn error(&self, message: String) -> ParseError {
        ParseError {
            position: self.pos,
            message,
        }
    }

    fn binding(&mut self) -> Result<SaltBinding, ParseError> {
        self.expect(Token::At)?;
        let event = self.expect_ident("salt event name")?;

        let mut modifiers = Vec::new();
        while self.peek() == Token::Dot {
            self.advance();
            modifiers.push(self.expect_ident("salt modifier")?);
        }

        let filters = if self.peek() == Token::LBracket {
            self.advance();
            let mut list = Vec::new();
            if self.peek() != Token::RBracket {
                loop {
                    list.push(self.expect_ident("salt filter")?);
                    if self.peek() == Token::Comma {
                        self.advance();
                        continue;
                    }
                    break;
                }
            }
            self.expect(Token::RBracket)?;
            list
        } else {
            Vec::new()
        };

        // A binding may be followed by nothing (attribute value carries the
        // action) or by an action directly (used in test helpers).
        let action = if self.peek() == Token::Eof {
            None
        } else {
            Some(self.action()?)
        };

        Ok(SaltBinding {
            event,
            modifiers,
            filters,
            action,
        })
    }

    fn action(&mut self) -> Result<SaltAction, ParseError> {
        let mut name = self.expect_ident("salt action name")?;

        while self.peek() == Token::Dot {
            self.advance();
            name.push('-');
            name.push_str(&self.expect_ident("salt action name")?);
        }

        self.expect(Token::LParen)?;

        let mut args = Vec::new();
        if self.peek() != Token::RParen {
            loop {
                args.push(self.arg()?);
                if self.peek() == Token::Comma {
                    self.advance();
                    continue;
                }
                break;
            }
        }

        self.expect(Token::RParen)?;

        Ok(SaltAction { name, args })
    }

    fn arg(&mut self) -> Result<SaltArg, ParseError> {
        match self.peek() {
            Token::String(value) => {
                self.advance();
                Ok(SaltArg::String(value))
            }
            Token::LBracket => {
                self.advance();
                let mut items = Vec::new();
                if self.peek() != Token::RBracket {
                    loop {
                        items.push(self.expect_string("salt array item")?);
                        if self.peek() == Token::Comma {
                            self.advance();
                            continue;
                        }
                        break;
                    }
                }
                self.expect(Token::RBracket)?;
                Ok(SaltArg::Strings(items))
            }
            Token::LBrace => Ok(SaltArg::Object(self.object()?)),
            Token::Ident(name) if name == "scope" => self.scope(),
            token => Err(self.error(format!("unexpected token `{token:?}` in salt argument"))),
        }
    }

    fn scope(&mut self) -> Result<SaltArg, ParseError> {
        self.advance(); // consume `scope`
        self.expect(Token::LParen)?;
        let kind_str = self.expect_string("salt scope kind")?;
        let kind = match kind_str.as_str() {
            "parent" => ScopeKind::Parent,
            "closest" => ScopeKind::Closest,
            "children" => ScopeKind::Children,
            "siblings" => ScopeKind::Siblings,
            _ => {
                return Err(self.error(format!("unknown salt scope kind `{kind_str}`")));
            }
        };

        let selector = if self.peek() == Token::Comma {
            self.advance();
            Some(self.expect_string("salt scope selector")?)
        } else {
            None
        };

        self.expect(Token::RParen)?;
        Ok(SaltArg::Scope { kind, selector })
    }

    fn object(&mut self) -> Result<String, ParseError> {
        self.expect(Token::LBrace)?;
        let mut parts = vec!["{".to_string()];
        let mut first = true;

        if self.peek() != Token::RBrace {
            loop {
                if !first {
                    parts.push(",".to_string());
                }
                first = false;

                let key = self.expect_string("object key")?;
                parts.push(format!("\"{key}\""));
                self.expect(Token::Colon)?;
                parts.push(":".to_string());
                parts.push(self.object_value()?);

                if self.peek() == Token::Comma {
                    self.advance();
                    continue;
                }
                break;
            }
        }

        self.expect(Token::RBrace)?;
        parts.push("}".to_string());
        Ok(parts.join(""))
    }

    fn object_value(&mut self) -> Result<String, ParseError> {
        match self.peek() {
            Token::String(value) => {
                self.advance();
                Ok(format!("\"{value}\""))
            }
            Token::Ident(name) => {
                self.advance();
                Ok(name)
            }
            Token::LBrace => self.object(),
            Token::LBracket => {
                self.advance();
                let mut parts = vec!["[".to_string()];
                let mut first = true;
                if self.peek() != Token::RBracket {
                    loop {
                        if !first {
                            parts.push(",".to_string());
                        }
                        first = false;
                        parts.push(self.object_value()?);
                        if self.peek() == Token::Comma {
                            self.advance();
                            continue;
                        }
                        break;
                    }
                }
                self.expect(Token::RBracket)?;
                parts.push("]".to_string());
                Ok(parts.join(""))
            }
            token => Err(self.error(format!("unexpected token `{token:?}` in object value"))),
        }
    }

    fn expect_ident(&mut self, context: &str) -> Result<String, ParseError> {
        match self.advance() {
            Token::Ident(name) => Ok(name),
            token => Err(self.error(format!("expected {context}, found `{token:?}`"))),
        }
    }

    fn expect_string(&mut self, context: &str) -> Result<String, ParseError> {
        match self.advance() {
            Token::String(value) => Ok(value),
            token => Err(self.error(format!("expected {context}, found `{token:?}`"))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_simple_binding() {
        let binding = parse_binding("@click.prevent-default[esc]").unwrap();
        assert_eq!(binding.event, "click");
        assert_eq!(binding.modifiers, vec!["prevent-default"]);
        assert_eq!(binding.filters, vec!["esc"]);
        assert!(binding.action.is_none());
    }

    #[test]
    fn parses_binding_with_multiple_modifiers_and_filters() {
        let binding = parse_binding("@keydown.prevent-default.stop-propagation[ctrl, s]").unwrap();
        assert_eq!(binding.event, "keydown");
        assert_eq!(
            binding.modifiers,
            vec!["prevent-default", "stop-propagation"]
        );
        assert_eq!(binding.filters, vec!["ctrl", "s"]);
    }

    #[test]
    fn parses_action_call() {
        let action = parse_action("send('.menu', 'close')").unwrap();
        assert_eq!(action.name, "send");
        assert_eq!(action.args.len(), 2);
    }

    #[test]
    fn parses_dotted_action_name() {
        let action = parse_action("get.component('/card', '#slot')").unwrap();
        assert_eq!(action.name, "get-component");
        assert_eq!(action.args.len(), 2);
    }

    #[test]
    fn parses_scope_argument() {
        let action = parse_action("toggle(scope('parent', '.menu'), 'open')").unwrap();
        let SaltArg::Scope { kind, selector } = &action.args[0] else {
            panic!("expected scope arg");
        };
        assert!(matches!(kind, ScopeKind::Parent));
        assert_eq!(selector.as_deref(), Some(".menu"));
    }

    #[test]
    fn parses_object_argument() {
        let action = parse_action("request({'method': 'DELETE', 'url': '/x'})").unwrap();
        let SaltArg::Object(json) = &action.args[0] else {
            panic!("expected object arg");
        };
        assert!(json.contains('"'));
        assert!(crate::json::decode(json).is_ok());
    }
}
