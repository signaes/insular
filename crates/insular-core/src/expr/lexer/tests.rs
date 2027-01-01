//! Tests for the expression lexer.

#![allow(clippy::unwrap_used, clippy::expect_used)] // Tests fail fast by panicking; production paths deny both lints.

use crate::Value;
use crate::expr::token::Token;

use super::{LexError, lex};

#[test]
fn lexes_simple_expression() {
    let tokens = lex("user.name == 'Ada'").unwrap();
    assert_eq!(tokens[0], Token::Ident("user".to_string()));
    assert_eq!(tokens[1], Token::Dot);
    assert_eq!(tokens[2], Token::Ident("name".to_string()));
    assert_eq!(tokens[3], Token::Eq);
    assert_eq!(tokens[4], Token::String("Ada".to_string()));
    assert_eq!(tokens[5], Token::Eof);
}

#[test]
fn lexes_operators() {
    let tokens = lex("a || b && c ?? d").unwrap();
    assert_eq!(tokens[1], Token::Or);
    assert_eq!(tokens[3], Token::And);
    assert_eq!(tokens[5], Token::Coalesce);
}

#[test]
fn lexes_comparisons() {
    let tokens = lex("a == b != c < d <= e > f >= g").unwrap();
    assert_eq!(tokens[1], Token::Eq);
    assert_eq!(tokens[3], Token::Ne);
    assert_eq!(tokens[5], Token::Lt);
    assert_eq!(tokens[7], Token::Le);
    assert_eq!(tokens[9], Token::Gt);
    assert_eq!(tokens[11], Token::Ge);
}

#[test]
fn lexes_numbers_and_literals() {
    let tokens = lex("true false null 42 1.5").unwrap();
    assert_eq!(tokens[0], Token::True);
    assert_eq!(tokens[1], Token::False);
    assert_eq!(tokens[2], Token::Null);
    assert_eq!(tokens[3], Token::Number(Value::Int(42)));
    assert_eq!(tokens[4], Token::Number(Value::Float(1.5)));
}

#[test]
fn lexes_numbers_at_integer_and_float_boundaries() {
    let near_max_float = format!("1{}.0", "0".repeat(308));
    let cases = [
        ("0", Token::Number(Value::Int(0))),
        ("9223372036854775807", Token::Number(Value::Int(i64::MAX))),
        ("0.0", Token::Number(Value::Float(0.0))),
        ("1.5", Token::Number(Value::Float(1.5))),
        (&near_max_float, Token::Number(Value::Float(1e308))),
    ];

    for (input, expected) in cases {
        assert_eq!(lex(input).unwrap()[0], expected, "{input}");
    }
}

#[test]
fn rejects_overflowing_numeric_literals() {
    let huge_integer = "9".repeat(400);
    let huge_float = format!("{}.0", "9".repeat(400));
    let cases = [
        ("9223372036854775808".to_string(), 0),
        (huge_integer.clone(), 0),
        (format!("items[{huge_integer}]"), 6),
        (huge_float, 0),
        (format!("1{}.0", "0".repeat(309)), 0),
    ];

    for (input, position) in cases {
        assert_eq!(
            lex(&input).unwrap_err(),
            LexError::InvalidNumber { position },
            "{input}"
        );
    }
}

#[test]
fn rejects_unterminated_string() {
    let err = lex("\"hi").unwrap_err();
    assert!(matches!(err, LexError::UnterminatedString { .. }));
}

#[test]
fn lexes_conditional_and_literal_punctuation() {
    assert_eq!(
        lex("a ? b : c").unwrap(),
        vec![
            Token::Ident("a".to_string()),
            Token::Question,
            Token::Ident("b".to_string()),
            Token::Colon,
            Token::Ident("c".to_string()),
            Token::Eof,
        ]
    );
    assert_eq!(
        lex("a ?? b").unwrap(),
        vec![
            Token::Ident("a".to_string()),
            Token::Coalesce,
            Token::Ident("b".to_string()),
            Token::Eof,
        ]
    );
    assert_eq!(
        lex("[]{}").unwrap(),
        vec![
            Token::LBracket,
            Token::RBracket,
            Token::LBrace,
            Token::RBrace,
            Token::Eof,
        ]
    );
}

#[test]
fn lexes_brackets() {
    let tokens = lex("items[0]").unwrap();
    assert_eq!(tokens[0], Token::Ident("items".to_string()));
    assert_eq!(tokens[1], Token::LBracket);
    assert_eq!(tokens[2], Token::Number(Value::Int(0)));
    assert_eq!(tokens[3], Token::RBracket);
    assert_eq!(tokens[4], Token::Eof);
}

#[test]
fn lexes_punctuation() {
    let tokens = lex("()[].,").unwrap();
    assert_eq!(
        tokens,
        vec![
            Token::LParen,
            Token::RParen,
            Token::LBracket,
            Token::RBracket,
            Token::Dot,
            Token::Comma,
            Token::Eof,
        ]
    );
}

#[test]
fn lexes_bang_and_not_equal() {
    let tokens = lex("!a != b").unwrap();
    assert_eq!(tokens[0], Token::Bang);
    assert_eq!(tokens[2], Token::Ne);
}

#[test]
fn lexes_string_escapes() {
    let tokens = lex(r#""a\"b\'c\\d\ne\tf\rg""#).unwrap();
    assert_eq!(tokens[0], Token::String("a\"b'c\\d\ne\tf\rg".to_string()));
}

#[test]
fn rejects_invalid_escape() {
    let err = lex(r#""\q""#).unwrap_err();
    assert!(matches!(err, LexError::InvalidEscape { .. }));
}

#[test]
fn rejects_escape_at_end_of_input() {
    let err = lex("\"\\").unwrap_err();
    assert!(matches!(err, LexError::UnterminatedString { .. }));
}

#[test]
fn rejects_unexpected_character() {
    let err = lex("a $ b").unwrap_err();
    assert_eq!(
        err,
        LexError::UnexpectedCharacter {
            position: 2,
            character: '$',
        }
    );
}

#[test]
fn rejects_dangling_operator() {
    let cases = [("|", '\0'), ("&", '\0'), ("=", '\0'), ("|a", 'a')];

    for (input, character) in cases {
        let err = lex(input).unwrap_err();
        assert_eq!(
            err,
            LexError::UnexpectedCharacter {
                position: 1,
                character,
            },
            "{input}"
        );
    }
}

#[test]
fn dot_not_followed_by_digit_is_not_a_float() {
    let tokens = lex("1.foo").unwrap();
    assert_eq!(tokens[0], Token::Number(Value::Int(1)));
    assert_eq!(tokens[1], Token::Dot);
    assert_eq!(tokens[2], Token::Ident("foo".to_string()));
}

#[test]
fn lex_error_display() {
    let cases = [
        (
            LexError::UnexpectedCharacter {
                position: 2,
                character: '$',
            },
            "unexpected character '$' at byte 2",
        ),
        (
            LexError::UnterminatedString { position: 4 },
            "unterminated string starting at byte 4",
        ),
        (
            LexError::InvalidEscape { position: 3 },
            "invalid escape sequence at byte 3",
        ),
        (
            LexError::InvalidNumber { position: 1 },
            "invalid number at byte 1",
        ),
    ];

    for (error, expected) in cases {
        assert_eq!(error.to_string(), expected);
    }
}
