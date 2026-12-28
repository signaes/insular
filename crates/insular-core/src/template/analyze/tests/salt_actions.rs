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

#[test]
fn salt_set_attr_action_parses_with_toggle_pair_and_scope() {
    let template = analyze(
        r#"<button @click="set-attr(scope('closest', '.item'), 'aria-expanded', 'true', 'false')">x</button>"#,
        Path::new("page.html"),
    )
    .unwrap();

    let Node::Element(el) = &template.roots[0] else {
        panic!("expected element");
    };
    let action = el.salt[0].action.as_ref().unwrap();
    assert_eq!(action.name, "set-attr");
    assert_eq!(action.args.len(), 4);

    let SaltArg::Scope { kind, selector } = &action.args[0] else {
        panic!("expected scope argument");
    };
    assert_eq!(*kind, crate::template::ast::ScopeKind::Closest);
    assert_eq!(selector.as_deref(), Some(".item"));
    let SaltArg::String(name) = &action.args[1] else {
        panic!("expected attribute name argument");
    };
    let SaltArg::String(value) = &action.args[2] else {
        panic!("expected attribute value argument");
    };
    let SaltArg::String(off) = &action.args[3] else {
        panic!("expected toggle off argument");
    };
    assert_eq!(name, "aria-expanded");
    assert_eq!(value, "true");
    assert_eq!(off, "false");
}

#[test]
fn salt_set_attr_accepts_literal_value_with_three_arguments() {
    let template = analyze(
        r#"<button @click="set-attr('#panel', 'aria-expanded', 'true')">x</button>"#,
        Path::new("page.html"),
    )
    .unwrap();

    let Node::Element(el) = &template.roots[0] else {
        panic!("expected element");
    };
    let action = el.salt[0].action.as_ref().unwrap();
    assert_eq!(action.name, "set-attr");
    assert_eq!(action.args.len(), 3);
}

#[test]
fn salt_set_attr_requires_three_arguments() {
    let err = analyze(
        r#"<button @click="set-attr('#panel', 'aria-expanded')">x</button>"#,
        Path::new("page.html"),
    )
    .unwrap_err();
    assert!(err.to_string().contains("requires at least 3 argument"));
}

#[test]
fn salt_set_attr_rejects_interpolated_values() {
    let err = analyze(
        r#"<button @click="set-attr('#panel', 'aria-expanded', '{{ value }}')">x</button>"#,
        Path::new("page.html"),
    )
    .unwrap_err();
    assert!(err.to_string().contains("must be static"));
}

#[test]
fn salt_set_url_action_parses_attribute_form_with_scope() {
    let template = analyze(
        r#"<button @click="set-url(scope('closest', '.card'), 'href', 'replace')">x</button>"#,
        Path::new("page.html"),
    )
    .unwrap();

    let Node::Element(el) = &template.roots[0] else {
        panic!("expected element");
    };
    let action = el.salt[0].action.as_ref().unwrap();
    assert_eq!(action.name, "set-url");
    assert_eq!(action.args.len(), 3);

    let SaltArg::Scope { kind, selector } = &action.args[0] else {
        panic!("expected scope argument");
    };
    assert_eq!(*kind, crate::template::ast::ScopeKind::Closest);
    assert_eq!(selector.as_deref(), Some(".card"));
    let SaltArg::String(attr) = &action.args[1] else {
        panic!("expected attribute argument");
    };
    let SaltArg::String(mode) = &action.args[2] else {
        panic!("expected mode argument");
    };
    assert_eq!(attr, "href");
    assert_eq!(mode, "replace");
}

#[test]
fn salt_set_url_action_parses_literal_form() {
    let template = analyze(
        r#"<button @click="set-url('?tab=details', 'push')">x</button>"#,
        Path::new("page.html"),
    )
    .unwrap();

    let Node::Element(el) = &template.roots[0] else {
        panic!("expected element");
    };
    let action = el.salt[0].action.as_ref().unwrap();
    assert_eq!(action.name, "set-url");
    assert_eq!(action.args.len(), 2);
}

#[test]
fn salt_set_url_requires_two_arguments() {
    let err = analyze(
        r#"<button @click="set-url('?tab=details')">x</button>"#,
        Path::new("page.html"),
    )
    .unwrap_err();
    assert!(err.to_string().contains("requires at least 2 argument"));
}

#[test]
fn salt_set_url_rejects_interpolated_url() {
    let err = analyze(
        r#"<button @click="set-url('?product={{ slug }}', 'replace')">x</button>"#,
        Path::new("page.html"),
    )
    .unwrap_err();
    assert!(err.to_string().contains("must be static"));
}

#[test]
fn salt_toggle_exclusive_action_parses() {
    let template = analyze(
        r#"<button @click.prevent-default="toggle-exclusive('.accordion .item', scope('closest', '.item'), 'item--open')">x</button>"#,
        Path::new("page.html"),
    )
    .unwrap();

    let Node::Element(el) = &template.roots[0] else {
        panic!("expected element");
    };
    let action = el.salt[0].action.as_ref().unwrap();
    assert_eq!(action.name, "toggle-exclusive");
    assert_eq!(action.args.len(), 3);

    let SaltArg::Scope { kind, selector } = &action.args[1] else {
        panic!("expected scope argument");
    };
    assert_eq!(*kind, crate::template::ast::ScopeKind::Closest);
    assert_eq!(selector.as_deref(), Some(".item"));
}

#[test]
fn salt_toggle_exclusive_accepts_selector_list_group() {
    let template = analyze(
        r#"<button @click="toggle-exclusive(['.a', '.b'], scope('closest', '.item'), 'open')">x</button>"#,
        Path::new("page.html"),
    )
    .unwrap();

    let Node::Element(el) = &template.roots[0] else {
        panic!("expected element");
    };
    let action = el.salt[0].action.as_ref().unwrap();
    assert_eq!(action.name, "toggle-exclusive");
    assert_eq!(action.args.len(), 3);

    let SaltArg::Strings(group) = &action.args[0] else {
        panic!("expected selector list argument");
    };
    assert_eq!(group, &vec![".a".to_string(), ".b".to_string()]);
}

#[test]
fn salt_toggle_exclusive_requires_three_arguments() {
    let err = analyze(
        r#"<button @click="toggle-exclusive('.item', scope('closest', '.item'))">x</button>"#,
        Path::new("page.html"),
    )
    .unwrap_err();
    assert!(err.to_string().contains("requires at least 3 argument"));
}

#[test]
fn salt_toggle_exclusive_rejects_interpolated_values() {
    let err = analyze(
        r#"<button @click="toggle-exclusive('{{ group }}', scope('closest', '.item'), 'open')">x</button>"#,
        Path::new("page.html"),
    )
    .unwrap_err();
    assert!(err.to_string().contains("must be static"));
}
