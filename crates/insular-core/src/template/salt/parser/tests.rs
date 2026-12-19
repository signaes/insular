//! Tests for the Salt parser.

#![allow(clippy::unwrap_used, clippy::expect_used)] // Tests fail fast by panicking; production paths deny both lints.

use crate::template::salt::ast::{SaltArg, ScopeKind};

use super::{parse_action, parse_binding};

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

#[test]
fn parses_binding_with_inline_action() {
    let binding = parse_binding("@click toggle('.menu', 'open')").unwrap();
    let action = binding.action.unwrap();
    assert_eq!(action.name, "toggle");
    assert_eq!(action.args.len(), 2);
}

#[test]
fn parses_binding_with_empty_filter_list() {
    let binding = parse_binding("@keydown[]").unwrap();
    assert!(binding.filters.is_empty());
}

#[test]
fn parses_zero_argument_action() {
    let action = parse_action("show()").unwrap();
    assert_eq!(action.name, "show");
    assert!(action.args.is_empty());
}

#[test]
fn parses_array_arguments() {
    let empty = parse_action("send([], 'x')").unwrap();
    assert!(matches!(empty.args[0], SaltArg::Strings(ref items) if items.is_empty()));

    let items = parse_action("send(['a', 'b'])").unwrap();
    let SaltArg::Strings(list) = &items.args[0] else {
        panic!("expected strings");
    };
    assert_eq!(list, &vec!["a".to_string(), "b".to_string()]);
}

#[test]
fn parses_nested_object_and_array_values() {
    let action = parse_action("request({'a': true, 'b': {'c': ['x', 'y']}, 'd': []})").unwrap();
    let SaltArg::Object(json) = &action.args[0] else {
        panic!("expected object");
    };
    assert_eq!(json, r#"{"a":true,"b":{"c":["x","y"]},"d":[]}"#);
    assert!(crate::json::decode(json).is_ok());

    let empty = parse_action("request({})").unwrap();
    let SaltArg::Object(json) = &empty.args[0] else {
        panic!("expected object");
    };
    assert_eq!(json, "{}");
}

#[test]
fn rejects_lex_and_parse_errors() {
    let binding_errors = ["@", "@click.", "@.", "@[esc]", "$"];
    for input in binding_errors {
        assert!(parse_binding(input).is_err(), "{input}");
    }

    let action_errors = [
        "$",
        "toggle",
        "show() extra",
        "send(,)",
        "send(scope(1))",
        "send(['a']) extra",
        "send(['a',])",
        "send(['a'",
        "send(['a' 'b'])",
        "request({'a': (})",
        "request({'a': 'b',})",
        "request({'a': ['b',]})",
    ];
    for input in action_errors {
        assert!(parse_action(input).is_err(), "{input}");
    }
}
