//! Tests for the Salt lexer.

#![allow(clippy::unwrap_used, clippy::expect_used)] // Tests fail fast by panicking; production paths deny both lints.

use crate::template::salt::token::Token;

use super::lex;

#[test]
fn lexes_simple_binding() {
    let tokens = lex("@click.prevent-default[esc]").unwrap();
    assert_eq!(
        tokens,
        vec![
            Token::At,
            Token::Ident("click".to_string()),
            Token::Dot,
            Token::Ident("prevent-default".to_string()),
            Token::LBracket,
            Token::Ident("esc".to_string()),
            Token::RBracket,
            Token::Eof,
        ]
    );
}

#[test]
fn lexes_action_call() {
    let tokens = lex("toggle('.menu', 'open')").unwrap();
    assert_eq!(
        tokens,
        vec![
            Token::Ident("toggle".to_string()),
            Token::LParen,
            Token::String(".menu".to_string()),
            Token::Comma,
            Token::String("open".to_string()),
            Token::RParen,
            Token::Eof,
        ]
    );
}

#[test]
fn reports_unterminated_string() {
    let err = lex("'open").unwrap_err();
    assert!(err.message.contains("unterminated"));
}

#[test]
fn lexes_all_punctuation() {
    let tokens = lex("@.[](){},:").unwrap();
    assert_eq!(
        tokens,
        vec![
            Token::At,
            Token::Dot,
            Token::LBracket,
            Token::RBracket,
            Token::LParen,
            Token::RParen,
            Token::LBrace,
            Token::RBrace,
            Token::Comma,
            Token::Colon,
            Token::Eof,
        ]
    );
}

#[test]
fn lexes_string_escapes() {
    let tokens = lex(r#"'a\nb\tc\rd\\e\'f\"g\xh'"#).unwrap();
    assert_eq!(tokens[0], Token::String("a\nb\tc\rd\\e'f\"gxh".to_string()));
}

#[test]
fn reports_unterminated_string_escape() {
    let err = lex(r#"'abc\"#).unwrap_err();
    assert_eq!(err.offset, 4);
    assert!(err.message.contains("unterminated string escape"));
}

#[test]
fn reports_unexpected_character() {
    let err = lex("toggle($)").unwrap_err();
    assert_eq!(err.offset, 7);
    assert_eq!(err.message, "unexpected character `$`");
    assert_eq!(err.to_string(), "unexpected character `$` at offset 7");
}

#[test]
fn lexes_identifier_at_end_of_input() {
    assert_eq!(
        lex("click").unwrap(),
        vec![Token::Ident("click".to_string()), Token::Eof]
    );
}
