//! Tests for JSON encoding and decoding.

#![allow(clippy::unwrap_used, clippy::expect_used)] // Tests fail fast by panicking; production paths deny both lints.

use std::collections::BTreeMap;

use crate::Value;

use super::JsonError;

#[test]
fn round_trip() {
    let value = Value::Map(BTreeMap::from([
        ("null".to_string(), Value::Null),
        ("bool".to_string(), Value::Bool(true)),
        ("int".to_string(), Value::Int(-42)),
        ("float".to_string(), Value::Float(1.5)),
        ("string".to_string(), Value::from("hello \"world\"")),
        (
            "list".to_string(),
            Value::List(vec![Value::Int(1), Value::Int(2)]),
        ),
    ]));

    let json = value.to_json();
    let decoded = Value::from_json(&json).unwrap();
    assert_eq!(value, decoded);
}

#[test]
fn decode_object() {
    let value = Value::from_json(r#"{"name":"Ada","age":42}"#).unwrap();
    let map = value.get("name").unwrap();
    assert_eq!(map, &Value::from("Ada"));
}

#[test]
fn decode_array() {
    let value = Value::from_json(r#"[1,2,3]"#).unwrap();
    assert_eq!(value.index(1), Some(&Value::Int(2)));
}

#[test]
fn decode_string_escapes() {
    let value = Value::from_json(r#""hello\nworld""#).unwrap();
    assert_eq!(value, Value::from("hello\nworld"));
}

#[test]
fn decode_rejects_trailing_garbage() {
    let err = Value::from_json(r#"42x"#).unwrap_err();
    assert!(matches!(err, JsonError::UnexpectedCharacter { .. }));
}

#[test]
fn decode_rejects_unclosed_string() {
    let err = Value::from_json(r#""hello"#).unwrap_err();
    assert_eq!(err, JsonError::UnexpectedEnd);
}

#[test]
fn decode_rejects_invalid_escape() {
    let err = Value::from_json(r#""\q""#).unwrap_err();
    assert!(matches!(err, JsonError::InvalidEscape { .. }));
}

#[test]
fn encode_escapes_special_characters() {
    let value = Value::from("a\nb\tc\"d");
    assert_eq!(value.to_json(), r#""a\nb\tc\"d""#);
}

#[test]
fn encode_covers_all_scalar_and_escape_forms() {
    assert_eq!(Value::Bool(false).to_json(), "false");
    assert_eq!(Value::List(Vec::new()).to_json(), "[]");
    assert_eq!(Value::Map(BTreeMap::new()).to_json(), "{}");
    assert_eq!(
        Value::from("a\\b\u{0008}\u{000C}\r\u{0001}").to_json(),
        r#""a\\b\b\f\r\u0001""#
    );
}

#[test]
fn decode_covers_literals_and_whitespace() {
    assert_eq!(Value::from_json(" \n\t null ").unwrap(), Value::Null);
    assert_eq!(Value::from_json("false").unwrap(), Value::Bool(false));
    assert_eq!(Value::from_json("0").unwrap(), Value::Int(0));
    assert_eq!(Value::from_json("-0").unwrap(), Value::Int(0));
    assert_eq!(Value::from_json("1.5").unwrap(), Value::Float(1.5));
    assert_eq!(Value::from_json("-1.5").unwrap(), Value::Float(-1.5));
    assert_eq!(Value::from_json("1e3").unwrap(), Value::Float(1000.0));
    assert_eq!(Value::from_json("1E+3").unwrap(), Value::Float(1000.0));
    assert_eq!(Value::from_json("1e-3").unwrap(), Value::Float(0.001));
    assert_eq!(Value::from_json("[]").unwrap(), Value::List(Vec::new()));
    assert_eq!(Value::from_json("{}").unwrap(), Value::Map(BTreeMap::new()));
}

#[test]
fn decode_rejects_malformed_input() {
    let cases = [
        "",
        "@",
        "tru",
        "fals",
        "nul",
        "-",
        "1.",
        "1e",
        "1e+",
        "999999999999999999999999",
        "[1,]",
        "[1 2]",
        "[1",
        "[1}",
        "{1: 2}",
        r#"{"a" 1}"#,
        r#"{"a": 1,}"#,
        r#"{"a": 1 "b": 2}"#,
        r#"{"a": 1]"#,
        r#"{"a": 1"#,
    ];

    for input in cases {
        assert!(Value::from_json(input).is_err(), "{input:?}");
    }
}

#[test]
fn decode_rejects_invalid_string_escapes() {
    let cases = [
        (r#""abc\"#, JsonError::UnexpectedEnd),
        (r#""\u12"#, JsonError::UnexpectedEnd),
        (r#""\u12G4""#, JsonError::InvalidEscape { position: 5 }),
        (r#""\uD800""#, JsonError::InvalidUtf8 { position: 1 }),
    ];

    for (input, expected) in cases {
        assert_eq!(Value::from_json(input).unwrap_err(), expected, "{input}");
    }
}

#[test]
fn decode_decodes_every_string_escape() {
    let value = Value::from_json(r#""\"\\\/\b\f\n\r\t\u0041""#).unwrap();
    assert_eq!(value, Value::from("\"\\/\u{0008}\u{000C}\n\r\tA"));
}

#[test]
fn json_error_display() {
    let cases = [
        (JsonError::UnexpectedEnd, "unexpected end of JSON input"),
        (
            JsonError::UnexpectedCharacter {
                position: 2,
                expected: "a value".to_string(),
            },
            "unexpected character at byte 2, expected a value",
        ),
        (
            JsonError::InvalidNumber { position: 1 },
            "invalid number at byte 1",
        ),
        (
            JsonError::InvalidEscape { position: 3 },
            "invalid escape at byte 3",
        ),
        (
            JsonError::InvalidUtf8 { position: 4 },
            "invalid UTF-8 at byte 4",
        ),
    ];

    for (error, expected) in cases {
        assert_eq!(error.to_string(), expected);
    }
}
