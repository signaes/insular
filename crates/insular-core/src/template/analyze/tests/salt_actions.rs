//! Tests for salt action arguments and scopes.

use super::*;

#[test]
fn salt_bridge_get_action_parses() {
    let template = analyze(
        r#"<button @mouseover="get('/preview.html', '#tooltip', 'innerHTML')">x</button>"#,
        Path::new("page.html"),
    )
    .unwrap();

    let Node::Element(el) = &template.roots[0] else {
        panic!("expected element");
    };
    let action = el.salt[0].action.as_ref().unwrap();
    assert_eq!(action.name, "get");
    assert_eq!(action.args.len(), 3);
}

#[test]
fn salt_bridge_post_action_parses() {
    let template = analyze(
        r#"<form @submit.prevent-default="post('/api/contact', '#result')">x</form>"#,
        Path::new("page.html"),
    )
    .unwrap();

    let Node::Element(el) = &template.roots[0] else {
        panic!("expected element");
    };
    let action = el.salt[0].action.as_ref().unwrap();
    assert_eq!(action.name, "post");
    assert_eq!(action.args.len(), 2);
}

#[test]
fn salt_bridge_request_action_parses_object() {
    let template = analyze(
        r#"<button @click="request({'method': 'DELETE', 'url': '/api/items/1'})">x</button>"#,
        Path::new("page.html"),
    )
    .unwrap();

    let Node::Element(el) = &template.roots[0] else {
        panic!("expected element");
    };
    let action = el.salt[0].action.as_ref().unwrap();
    assert_eq!(action.name, "request");
    assert_eq!(action.args.len(), 1);

    let SaltArg::Object(obj) = &action.args[0] else {
        panic!("expected object argument");
    };
    assert!(obj.contains("\"method\""));
    assert!(obj.contains("\"DELETE\""));
}

#[test]
fn salt_bridge_request_rejects_invalid_json() {
    let err = analyze(
        r#"<button @click="request({'method': 'DELETE', 'url': })">x</button>"#,
        Path::new("page.html"),
    )
    .unwrap_err();
    assert!(!err.diagnostics.is_empty());
}

#[test]
fn salt_scope_parent_parses() {
    let template = analyze(
        r#"<button @click="toggle(scope('parent', '.menu'), 'open')">x</button>"#,
        Path::new("page.html"),
    )
    .unwrap();

    let Node::Element(el) = &template.roots[0] else {
        panic!("expected element");
    };
    let action = el.salt[0].action.as_ref().unwrap();
    assert_eq!(action.name, "toggle");
    assert_eq!(action.args.len(), 2);

    let SaltArg::Scope { kind, selector } = &action.args[0] else {
        panic!("expected scope argument");
    };
    assert_eq!(*kind, crate::template::ast::ScopeKind::Parent);
    assert_eq!(selector.as_deref(), Some(".menu"));
}

#[test]
fn salt_scope_without_selector_parses() {
    let template = analyze(
        r#"<button @click="send(scope('siblings'), 'close')">x</button>"#,
        Path::new("page.html"),
    )
    .unwrap();

    let Node::Element(el) = &template.roots[0] else {
        panic!("expected element");
    };
    let action = el.salt[0].action.as_ref().unwrap();

    let SaltArg::Scope { kind, selector } = &action.args[0] else {
        panic!("expected scope argument");
    };
    assert_eq!(*kind, crate::template::ast::ScopeKind::Siblings);
    assert_eq!(selector.as_deref(), None);
}

#[test]
fn salt_scope_unknown_kind_is_an_error() {
    let err = analyze(
        r#"<button @click="toggle(scope('ancestor', '.menu'), 'open')">x</button>"#,
        Path::new("page.html"),
    )
    .unwrap_err();
    assert!(err.to_string().contains("unknown salt scope kind"));
}
