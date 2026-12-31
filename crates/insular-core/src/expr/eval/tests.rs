//! Tests for expression evaluation.

#![allow(clippy::unwrap_used, clippy::expect_used)] // Tests fail fast by panicking; production paths deny both lints.

use std::collections::BTreeMap;

use crate::Value;
use crate::value;

use super::{ExprFunctions, NoFunctions, eval, eval_with_functions};

fn parse(input: &str) -> crate::expr::Expr {
    crate::expr::parse(input).unwrap()
}

struct EchoFunctions;

impl ExprFunctions for EchoFunctions {
    fn call(&self, name: &str, args: &[Value]) -> Option<Value> {
        if name == "echo" {
            Some(Value::List(args.to_vec()))
        } else {
            None
        }
    }
}

#[test]
fn evaluates_path() {
    let expr = parse("user.name");
    let props = value![{
        "user" => { "name" => "Ada" }
    }];
    let props = match props {
        Value::Map(map) => map,
        _ => panic!("expected map"),
    };

    assert_eq!(eval(&expr, &props, &BTreeMap::new()), Value::from("Ada"));
}

#[test]
fn evaluates_boolean_operators() {
    let props = BTreeMap::from([
        ("a".to_string(), Value::Bool(true)),
        ("b".to_string(), Value::Bool(false)),
    ]);

    assert_eq!(
        eval(&parse("a || b"), &props, &BTreeMap::new()),
        Value::Bool(true)
    );
    assert_eq!(
        eval(&parse("a && b"), &props, &BTreeMap::new()),
        Value::Bool(false)
    );
    assert_eq!(
        eval(&parse("!b"), &props, &BTreeMap::new()),
        Value::Bool(true)
    );
}

#[test]
fn evaluates_short_circuit_branches() {
    let props = BTreeMap::from([
        ("a".to_string(), Value::Bool(false)),
        ("b".to_string(), Value::from("right")),
    ]);

    assert_eq!(
        eval(&parse("a || b"), &props, &BTreeMap::new()),
        Value::from("right")
    );
    assert_eq!(
        eval(&parse("a && b"), &props, &BTreeMap::new()),
        Value::Bool(false)
    );
}

#[test]
fn evaluates_literals() {
    let props = BTreeMap::new();

    assert_eq!(
        eval(&parse("true"), &props, &BTreeMap::new()),
        Value::Bool(true)
    );
    assert_eq!(eval(&parse("null"), &props, &BTreeMap::new()), Value::Null);
    assert_eq!(
        eval(&parse("'hi'"), &props, &BTreeMap::new()),
        Value::from("hi")
    );
    assert_eq!(eval(&parse("42"), &props, &BTreeMap::new()), Value::Int(42));
}

#[test]
fn evaluates_conditional_with_insular_truthiness() {
    let locals = BTreeMap::new();
    let props = BTreeMap::from([
        ("empty_list".to_string(), Value::List(Vec::new())),
        ("empty_map".to_string(), Value::Map(BTreeMap::new())),
        ("zero".to_string(), Value::Int(0)),
        ("empty".to_string(), Value::from("")),
        ("open".to_string(), Value::Bool(true)),
    ]);

    let cases = [
        ("open ? 'yes' : 'no'", "yes"),
        ("missing ? 'yes' : 'no'", "no"),
        ("empty_list ? 'yes' : 'no'", "no"),
        ("empty_map ? 'yes' : 'no'", "no"),
        ("zero ? 'yes' : 'no'", "no"),
        ("empty ? 'yes' : 'no'", "no"),
        ("missing ? '1' : open ? '2' : '3'", "2"),
    ];

    for (input, expected) in cases {
        assert_eq!(
            eval(&parse(input), &props, &locals),
            Value::from(expected),
            "{input}"
        );
    }
}

#[test]
fn evaluates_array_and_object_literals() {
    let props = BTreeMap::from([
        ("z".to_string(), Value::from("last")),
        ("a".to_string(), Value::from("first")),
        ("n".to_string(), Value::Int(2)),
    ]);
    let locals = BTreeMap::new();

    assert_eq!(eval(&parse("[]"), &props, &locals), Value::List(Vec::new()));
    assert_eq!(
        eval(&parse("['a', n, true, null, [n]]"), &props, &locals),
        Value::List(vec![
            Value::from("a"),
            Value::Int(2),
            Value::Bool(true),
            Value::Null,
            Value::List(vec![Value::Int(2)]),
        ])
    );
    assert_eq!(
        eval(&parse("{ z: z, 'a': a, 2: n }"), &props, &locals),
        Value::Map(BTreeMap::from([
            ("2".to_string(), Value::Int(2)),
            ("a".to_string(), Value::from("first")),
            ("z".to_string(), Value::from("last")),
        ]))
    );
    assert_eq!(
        eval(&parse("{ a: 1, a: 2 }"), &props, &locals),
        value![{ "a" => 2 }]
    );
}

#[test]
fn evaluates_coalesce() {
    let props = BTreeMap::from([
        ("a".to_string(), Value::Null),
        ("b".to_string(), Value::from("fallback")),
        ("c".to_string(), Value::from("present")),
    ]);

    assert_eq!(
        eval(&parse("a ?? b"), &props, &BTreeMap::new()),
        Value::from("fallback")
    );
    assert_eq!(
        eval(&parse("c ?? b"), &props, &BTreeMap::new()),
        Value::from("present")
    );
}

#[test]
fn missing_path_returns_null() {
    let props = BTreeMap::new();
    assert_eq!(
        eval(&parse("missing"), &props, &BTreeMap::new()),
        Value::Null
    );
}

#[test]
fn locals_shadow_props() {
    let mut props = BTreeMap::new();
    props.insert("name".to_string(), Value::from("props"));

    let mut locals = BTreeMap::new();
    locals.insert("name".to_string(), Value::from("locals"));

    assert_eq!(eval(&parse("name"), &props, &locals), Value::from("locals"));
}

#[test]
fn evaluates_all_comparison_operators() {
    let props = BTreeMap::from([
        ("n".to_string(), Value::Int(3)),
        ("f".to_string(), Value::Float(3.0)),
        ("big".to_string(), Value::Int(4)),
        ("text".to_string(), Value::from("a")),
        ("later".to_string(), Value::from("b")),
    ]);
    let locals = BTreeMap::new();

    let cases = [
        ("n == f", true),
        ("f == n", true),
        ("n == n", true),
        ("text == text", true),
        ("n != f", false),
        ("n < big", true),
        ("n <= f", true),
        ("n > big", false),
        ("n >= f", true),
        ("f < f", false),
        ("f > n", false),
        ("f <= n", true),
        ("text < later", true),
        ("n < text", false),
    ];

    for (input, expected) in cases {
        assert_eq!(
            eval(&parse(input), &props, &locals),
            Value::Bool(expected),
            "{input}"
        );
    }
}

#[test]
fn compares_int_and_float() {
    let props = BTreeMap::from([
        ("n".to_string(), Value::Int(3)),
        ("f".to_string(), Value::Float(3.0)),
    ]);

    assert_eq!(
        eval(&parse("n == f"), &props, &BTreeMap::new()),
        Value::Bool(true)
    );
}

#[test]
fn resolves_list_index_and_missing_segments() {
    let props = value![{
        "items" => [{ "name" => "Ada" }, { "name" => "Grace" }]
    }];
    let Value::Map(props) = props else {
        panic!("expected map");
    };
    let locals = BTreeMap::new();

    assert_eq!(
        eval(&parse("items.1.name"), &props, &locals),
        Value::from("Grace")
    );
    assert_eq!(eval(&parse("items[9]"), &props, &locals), Value::Null);
    assert_eq!(eval(&parse("items.missing"), &props, &locals), Value::Null);
    assert_eq!(eval(&parse("items.name"), &props, &locals), Value::Null);
    assert_eq!(
        eval(&crate::expr::Expr::Path(Vec::new()), &props, &locals),
        Value::Null
    );
    assert_eq!(
        eval(
            &crate::expr::Expr::Path(vec![crate::expr::PathSegment::Index(0)]),
            &props,
            &locals
        ),
        Value::Null
    );
}

#[test]
fn calls_registered_and_missing_functions() {
    let props = BTreeMap::new();
    let locals = BTreeMap::new();

    assert_eq!(eval(&parse("static('a')"), &props, &locals), Value::Null);

    let functions = EchoFunctions;
    assert_eq!(
        eval_with_functions(&parse("echo(a, 1)"), &props, &locals, &functions),
        Value::List(vec![Value::Null, Value::Int(1)])
    );
    assert_eq!(
        eval_with_functions(&parse("missing()"), &props, &locals, &functions),
        Value::Null
    );

    let no_functions = NoFunctions;
    assert_eq!(no_functions.call("anything", &[]), None);
}
