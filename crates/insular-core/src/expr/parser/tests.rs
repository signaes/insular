//! Tests for the expression parser.

#![allow(clippy::unwrap_used, clippy::expect_used)] // Tests fail fast by panicking; production paths deny both lints.

use std::collections::BTreeMap;

use crate::Value;
use crate::expr::ast::{Expr, PathSegment};
use crate::expr::{ExprError, LexError, ParseError};

use super::parse;

#[test]
fn parses_path() {
    let expr = parse("user.name").unwrap();
    assert_eq!(
        expr,
        Expr::Path(vec![
            PathSegment::Ident("user".to_string()),
            PathSegment::Ident("name".to_string()),
        ])
    );
}

#[test]
fn parses_comparison() {
    let expr = parse("user.age >= 18").unwrap();
    assert!(matches!(expr, Expr::Ge(_, _)));
}

#[test]
fn parses_boolean_precedence() {
    let expr = parse("a || b && c").unwrap();
    assert!(matches!(expr, Expr::Or(_, _)));
}

#[test]
fn parses_coalesce() {
    let expr = parse("a ?? b").unwrap();
    assert!(matches!(expr, Expr::Coalesce(_, _)));
}

#[test]
fn collects_root_identifiers() {
    let expr = parse("user.name || item.0.label").unwrap();
    let roots = expr.root_identifiers();
    assert_eq!(roots, vec!["user".to_string(), "item".to_string()]);
}

#[test]
fn parses_bracket_index() {
    let expr = parse("collections.blog[0].title").unwrap();
    assert_eq!(
        expr,
        Expr::Path(vec![
            PathSegment::Ident("collections".to_string()),
            PathSegment::Ident("blog".to_string()),
            PathSegment::Index(0),
            PathSegment::Ident("title".to_string()),
        ])
    );
}

#[test]
fn bracket_index_requires_integer() {
    assert!(parse("items[foo]").is_err());
}

#[test]
fn parses_literals() {
    assert_eq!(parse("true").unwrap(), Expr::Literal(Value::Bool(true)));
    assert_eq!(parse("false").unwrap(), Expr::Literal(Value::Bool(false)));
    assert_eq!(parse("null").unwrap(), Expr::Literal(Value::Null));
    assert_eq!(parse("'hi'").unwrap(), Expr::Literal(Value::from("hi")));
    assert_eq!(parse("42").unwrap(), Expr::Literal(Value::Int(42)));
    assert_eq!(parse("1.5").unwrap(), Expr::Literal(Value::Float(1.5)));
}

#[test]
fn parses_conditional_right_associative_and_below_logical_or() {
    assert_eq!(
        parse("a ? b : c").unwrap(),
        Expr::Conditional {
            test: Box::new(Expr::Path(vec![PathSegment::Ident("a".to_string())])),
            consequent: Box::new(Expr::Path(vec![PathSegment::Ident("b".to_string())])),
            alternate: Box::new(Expr::Path(vec![PathSegment::Ident("c".to_string())])),
        }
    );
    let nested = parse("a || b ? c ? d : e : f").unwrap();
    let Expr::Conditional {
        test,
        consequent,
        alternate,
    } = nested
    else {
        panic!("expected conditional");
    };
    assert!(matches!(*test, Expr::Or(_, _)));
    assert!(matches!(*consequent, Expr::Conditional { .. }));
    assert!(matches!(*alternate, Expr::Path(_)));
    assert!(matches!(
        parse("a ? b : c").unwrap(),
        Expr::Conditional { .. }
    ));
}

#[test]
fn parses_array_and_object_literals() {
    assert_eq!(parse("[]").unwrap(), Expr::Array(Vec::new()));
    assert_eq!(parse("{}").unwrap(), Expr::Object(BTreeMap::new()));
    assert_eq!(
        parse("[1, 'a', nested]").unwrap(),
        Expr::Array(vec![
            Expr::Literal(Value::Int(1)),
            Expr::Literal(Value::from("a")),
            Expr::Path(vec![PathSegment::Ident("nested".to_string())]),
        ])
    );
    let object = parse("{ z: 1, 'a': true, 2: null, 1.5: 'f', nested: [1] }").unwrap();
    let Expr::Object(entries) = object else {
        panic!("expected object");
    };
    let keys: Vec<&str> = entries.keys().map(String::as_str).collect();
    assert_eq!(keys, vec!["1.5", "2", "a", "nested", "z"]);
    assert_eq!(
        entries.get("nested"),
        Some(&Expr::Array(vec![Expr::Literal(Value::Int(1))]))
    );
    assert_eq!(entries.get("a"), Some(&Expr::Literal(Value::Bool(true))));
}

#[test]
fn object_literal_duplicate_key_keeps_last_value() {
    let Expr::Object(entries) = parse("{ a: 1, a: 2 }").unwrap() else {
        panic!("expected object");
    };
    assert_eq!(entries.get("a"), Some(&Expr::Literal(Value::Int(2))));
}

#[test]
fn root_identifiers_cover_conditional_array_and_object() {
    let conditional = parse("cond ? a.b : c").unwrap();
    assert_eq!(
        conditional.root_identifiers(),
        vec!["cond".to_string(), "a".to_string(), "c".to_string()]
    );
    let array = parse("[a, 'x', [b, f(c)]]").unwrap();
    assert_eq!(
        array.root_identifiers(),
        vec!["a".to_string(), "b".to_string(), "c".to_string()]
    );
    let object = parse("{ b: beta, 'a': alpha }").unwrap();
    assert_eq!(
        object.root_identifiers(),
        vec!["alpha".to_string(), "beta".to_string()]
    );
}

#[test]
fn rejects_malformed_conditional_array_and_object_literals() {
    let cases = [
        "a ? b",
        "a ? b :",
        "a ? : c",
        "a ? b : c : d",
        "? b : c",
        "[1, 2",
        "[1,]",
        "[, 1]",
        "{a: 1",
        "{a: 1,}",
        "{a}",
        "{a:}",
        "{: 1}",
        "{a: 1 b: 2}",
        "{'a': 1, 'a': 2 trailing}",
    ];

    for input in cases {
        assert!(parse(input).is_err(), "{input}");
    }
}

#[test]
fn parses_calls_with_zero_or_many_arguments() {
    assert_eq!(
        parse("foo()").unwrap(),
        Expr::Call {
            name: "foo".to_string(),
            args: Vec::new(),
        }
    );
    assert_eq!(
        parse("static('a', 1, b)").unwrap(),
        Expr::Call {
            name: "static".to_string(),
            args: vec![
                Expr::Literal(Value::from("a")),
                Expr::Literal(Value::Int(1)),
                Expr::Path(vec![PathSegment::Ident("b".to_string())]),
            ],
        }
    );
}

#[test]
fn parses_parenthesized_expression() {
    let expr = parse("(a || b) && c").unwrap();
    assert!(matches!(expr, Expr::And(_, _)));
}

#[test]
fn parses_all_comparison_operators() {
    type ExprPredicate = fn(&Expr) -> bool;
    let cases: [(&str, ExprPredicate); 6] = [
        ("a == b", |e| matches!(e, Expr::Eq(_, _))),
        ("a != b", |e| matches!(e, Expr::Ne(_, _))),
        ("a < b", |e| matches!(e, Expr::Lt(_, _))),
        ("a <= b", |e| matches!(e, Expr::Le(_, _))),
        ("a > b", |e| matches!(e, Expr::Gt(_, _))),
        ("a >= b", |e| matches!(e, Expr::Ge(_, _))),
    ];

    for (input, is_expected) in cases {
        assert!(is_expected(&parse(input).unwrap()), "{input}");
    }
}

#[test]
fn parses_dot_index() {
    assert_eq!(
        parse("items.0.name").unwrap(),
        Expr::Path(vec![
            PathSegment::Ident("items".to_string()),
            PathSegment::Index(0),
            PathSegment::Ident("name".to_string()),
        ])
    );
}

#[test]
fn rejects_malformed_paths() {
    let cases = [
        "user.",
        "user.)",
        "items[",
        "items[foo]",
        "items[0",
        "foo(a,)",
    ];

    for input in cases {
        assert!(parse(input).is_err(), "{input}");
    }
}

#[test]
fn rejects_unexpected_tokens_and_trailing_input() {
    let cases = ["", ")", "!", "1 2"];

    for input in cases {
        assert!(parse(input).is_err(), "{input}");
    }
}

#[test]
fn rejects_overflowing_numeric_literal_as_lex_error() {
    let cases = [
        ("9223372036854775808".to_string(), 0),
        (format!("a[{}.0]", "9".repeat(400)), 2),
    ];

    for (input, position) in cases {
        let err = parse(&input).unwrap_err();
        assert_eq!(
            err,
            ExprError::Lex(LexError::InvalidNumber { position }),
            "{input}"
        );
    }
}

#[test]
fn parse_error_display() {
    let unexpected = ParseError::UnexpectedToken {
        token: crate::expr::token::Token::Eof,
        expected: "Eof".to_string(),
    };
    assert_eq!(unexpected.to_string(), "unexpected token Eof, expected Eof");
    assert_eq!(
        ParseError::UnexpectedEnd.to_string(),
        "unexpected end of expression"
    );
}

#[test]
fn expr_error_display_and_conversions() {
    let lex_error = LexError::InvalidNumber { position: 0 };
    let from_lex: ExprError = lex_error.into();
    assert!(matches!(from_lex, ExprError::Lex(_)));
    assert_eq!(from_lex.to_string(), "invalid number at byte 0");

    let parse_error = ParseError::UnexpectedEnd;
    let from_parse: ExprError = parse_error.into();
    assert!(matches!(from_parse, ExprError::Parse(_)));
    assert_eq!(from_parse.to_string(), "unexpected end of expression");
}

#[test]
fn root_identifiers_cover_every_expression_shape() {
    let literal = parse("42").unwrap();
    assert!(literal.root_identifiers().is_empty());

    let not = parse("!a").unwrap();
    assert_eq!(not.root_identifiers(), vec!["a".to_string()]);

    let binary_cases = [
        "a || b", "a && b", "a == b", "a != b", "a < b", "a <= b", "a > b", "a >= b", "a ?? b",
    ];

    for input in binary_cases {
        let expr = parse(input).unwrap();
        assert_eq!(
            expr.root_identifiers(),
            vec!["a".to_string(), "b".to_string()],
            "{input}"
        );
    }

    let call = parse("f(a, b.c)").unwrap();
    assert_eq!(
        call.root_identifiers(),
        vec!["a".to_string(), "b".to_string()]
    );

    let index_only = Expr::Path(vec![PathSegment::Index(0)]);
    assert!(index_only.root_identifiers().is_empty());
}
