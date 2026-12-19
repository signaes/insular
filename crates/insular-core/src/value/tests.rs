//! Tests for value conversions, truthiness, and the `value!` macro.

#![allow(clippy::unwrap_used, clippy::expect_used)] // Tests fail fast by panicking; production paths deny both lints.

use std::borrow::Cow;
use std::collections::BTreeMap;

use crate::value;

use super::*;

#[test]
fn conversions() {
    assert_eq!(Value::from(true), Value::Bool(true));
    assert_eq!(Value::from(1i8), Value::Int(1));
    assert_eq!(Value::from(2i16), Value::Int(2));
    assert_eq!(Value::from(7i32), Value::Int(7));
    assert_eq!(Value::from(9i64), Value::Int(9));
    assert_eq!(Value::from(4isize), Value::Int(4));
    assert_eq!(Value::from(3u8), Value::Int(3));
    assert_eq!(Value::from(5u16), Value::Int(5));
    assert_eq!(Value::from(6u32), Value::Int(6));
    assert_eq!(Value::from("hi"), Value::Str(Cow::Borrowed("hi")));
    assert_eq!(
        Value::from(String::from("hi")),
        Value::Str(Cow::Owned(String::from("hi")))
    );
    assert_eq!(Value::from(None::<i32>), Value::Null);
    assert_eq!(Value::from(Some(7)), Value::Int(7));
    assert_eq!(
        Value::from(vec![1i32, 2]),
        Value::List(vec![Value::Int(1), Value::Int(2)])
    );
}

#[test]
fn conversions_cover_remaining_primitives() {
    assert_eq!(
        Value::from(Cow::Borrowed("borrowed")),
        Value::from("borrowed")
    );
    assert_eq!(
        Value::from(Cow::Owned(String::from("owned"))),
        Value::from("owned")
    );
    assert_eq!(Value::from(1.5f64), Value::Float(1.5));
    assert_eq!(Value::from(0.5f32), Value::Float(0.5));
    assert_eq!(Value::try_from(7u64), Ok(Value::Int(7)));
    assert_eq!(Value::try_from(u64::MAX), Err(ValueError::OutOfRange));
    assert_eq!(Value::try_from(7usize), Ok(Value::Int(7)));
    let map = BTreeMap::from([("a".to_string(), Value::Int(1))]);
    assert_eq!(Value::from(map.clone()), Value::Map(map));
}

#[test]
fn usize_overflow() {
    assert_eq!(Value::try_from(usize::MAX), Err(ValueError::OutOfRange));
}

#[test]
fn get_and_index() {
    let value = value![{ "name" => "Ada", "items" => [10, 20] }];

    assert_eq!(value.get("name"), Some(&Value::Str(Cow::Borrowed("Ada"))));
    assert_eq!(value.get("missing"), None);
    assert_eq!(value.index(0), None);
    assert_eq!(Value::Int(1).get("name"), None);

    let items = value.get("items").unwrap();
    assert_eq!(items.index(0), Some(&Value::Int(10)));
}

#[test]
fn truthiness() {
    let cases = [
        (Value::Null, false),
        (Value::Bool(true), true),
        (Value::Bool(false), false),
        (Value::Int(0), false),
        (Value::Int(1), true),
        (Value::Float(0.0), false),
        (Value::Float(0.5), true),
        (Value::from(""), false),
        (Value::from("x"), true),
        (Value::List(vec![]), false),
        (Value::List(vec![Value::Null]), true),
        (Value::Map(BTreeMap::new()), false),
        (
            Value::Map(BTreeMap::from([("a".to_string(), Value::Null)])),
            true,
        ),
    ];

    for (value, expected) in cases {
        assert_eq!(value.is_truthy(), expected, "{value:?}");
    }
}

#[test]
fn accessors_and_text_conversion() {
    assert_eq!(Value::from("hello").as_str(), Some("hello"));
    assert_eq!(Value::Int(1).as_str(), None);

    let cases = [
        (Value::Null, ""),
        (Value::Bool(true), "true"),
        (Value::Int(-3), "-3"),
        (Value::Float(1.5), "1.5"),
        (Value::from("text"), "text"),
        (Value::List(vec![Value::Int(1)]), "[1]"),
        (
            Value::Map(BTreeMap::from([("a".to_string(), Value::Int(1))])),
            r#"{"a":1}"#,
        ),
    ];

    for (value, expected) in cases {
        assert_eq!(value.to_text(), expected, "{value:?}");
    }
}

#[test]
fn value_error_display() {
    assert_eq!(
        ValueError::OutOfRange.to_string(),
        "integer value out of range for Value::Int"
    );
}

#[test]
fn macro_builds_maps_and_lists() {
    let value = value![{
        "users" => [
            { "id" => 1, "name" => "Ada" },
            { "id" => 2, "name" => "Grace" }
        ]
    }];

    let users = value.get("users").unwrap();
    assert_eq!(
        users.index(0).unwrap().get("name"),
        Some(&Value::from("Ada"))
    );
}
