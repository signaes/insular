//! Tests for salt binding parsing and validation.

use super::*;

#[test]
fn salt_binding_parses_action_and_modifiers() {
    let template = analyze(
        r#"<button @click.prevent-default="toggle('.menu', 'open')">Menu</button>"#,
        Path::new("page.html"),
    )
    .unwrap();

    let Node::Element(el) = &template.roots[0] else {
        panic!("expected element");
    };
    assert_eq!(el.salt.len(), 1);
    assert_eq!(el.salt[0].event, "click");
    assert_eq!(el.salt[0].modifiers, vec!["prevent-default"]);
    assert!(el.salt[0].filters.is_empty());

    let action = el.salt[0].action.as_ref().unwrap();
    assert_eq!(action.name, "toggle");
    assert_eq!(action.args.len(), 2);
}

#[test]
fn salt_modifiers_only_binding_is_valid() {
    let template = analyze(
        r#"<a href="/" @click.stop-propagation>Home</a>"#,
        Path::new("page.html"),
    )
    .unwrap();

    let Node::Element(el) = &template.roots[0] else {
        panic!("expected element");
    };
    assert_eq!(el.salt[0].modifiers, vec!["stop-propagation"]);
    assert!(el.salt[0].action.is_none());
}

#[test]
fn salt_filters_only_on_keyboard_events() {
    let err = analyze(
        r#"<button @click[esc]="show('.panel')">x</button>"#,
        Path::new("page.html"),
    )
    .unwrap_err();
    assert!(err.to_string().contains("keyboard events"));
}

#[test]
fn salt_unknown_modifier_is_an_error() {
    let err = analyze(
        r#"<button @click.once="toggle('.menu', 'open')">x</button>"#,
        Path::new("page.html"),
    )
    .unwrap_err();
    assert!(err.to_string().contains("unknown salt modifier"));
}

#[test]
fn salt_unknown_action_is_an_error() {
    let err = analyze(
        r#"<button @click="noop('.menu')">x</button>"#,
        Path::new("page.html"),
    )
    .unwrap_err();
    assert!(err.to_string().contains("unknown salt action"));
}

#[test]
fn salt_on_component_invocation_is_an_error() {
    let dir = make_temp();
    write_file(&dir, "card.html", "<span></span>");
    write_file(
        &dir,
        "page.html",
        r#"<link rel="insular-import" href="./card.html"><card @click="toggle('.x','y')"></card>"#,
    );

    let err = analyze(
        &std::fs::read_to_string(dir.join("page.html")).unwrap(),
        &dir.join("page.html"),
    )
    .unwrap_err();
    assert!(err.to_string().contains("component invocations"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn salt_invalid_binding_syntax_is_an_error() {
    let cases = ["@click..prevent", "@click[esc"];

    for attr in cases {
        let source = format!(r#"<button {attr}="show('.x')">x</button>"#);
        let err = analyze(&source, Path::new("page.html")).unwrap_err();
        assert!(!err.diagnostics.is_empty(), "{source}");
    }
}

#[test]
fn salt_unknown_filter_is_an_error() {
    let err = analyze(
        r#"<button @keydown[foo]="show('.x')">x</button>"#,
        Path::new("page.html"),
    )
    .unwrap_err();
    assert!(err.to_string().contains("unknown salt filter"));
}

#[test]
fn salt_action_with_whitespace_only_is_empty_binding() {
    let err = analyze(r#"<button @click="   ">x</button>"#, Path::new("page.html")).unwrap_err();
    assert!(
        err.to_string()
            .contains("at least one modifier or one action")
    );
}

#[test]
fn salt_action_with_interpolation_is_an_error() {
    let err = analyze(
        r#"<button @click="toggle('{{ x }}', 'y')">x</button>"#,
        Path::new("page.html"),
    )
    .unwrap_err();
    assert!(err.to_string().contains("must be static"));
}

#[test]
fn salt_action_with_too_few_arguments_is_an_error() {
    let err = analyze(
        r#"<button @click="toggle('.x')">x</button>"#,
        Path::new("page.html"),
    )
    .unwrap_err();
    assert!(err.to_string().contains("requires at least 2 argument"));
}

#[test]
fn salt_named_key_and_modifier_filters_are_valid() {
    let template = analyze(
        r#"<button @keydown[esc,ctrl,shift,alt,meta,a]="show('.x')">x</button>"#,
        Path::new("page.html"),
    )
    .unwrap();
    let Node::Element(el) = &template.roots[0] else {
        panic!("expected element");
    };
    assert_eq!(
        el.salt[0].filters,
        vec!["esc", "ctrl", "shift", "alt", "meta", "a"]
    );
}

#[test]
fn salt_inside_island_template_is_allowed() {
    let dir = make_temp();
    write_file(
        &dir,
        "card.html",
        "<button @click=\"toggle('.x','y')\">x</button>",
    );
    write_file(
        &dir,
        "page.html",
        r#"<link rel="insular-import" href="./card.html"><card :island="c"></card>"#,
    );

    let template = analyze(
        &std::fs::read_to_string(dir.join("page.html")).unwrap(),
        &dir.join("page.html"),
    )
    .unwrap();

    let Node::Component(call) = &template.roots[0] else {
        panic!("expected component call");
    };
    assert_eq!(call.island, Some("c".to_string()));
    let has_salt = matches!(
        &call.def.template.roots[0],
        Node::Element(el) if !el.salt.is_empty()
    );
    assert!(has_salt);
    let _ = std::fs::remove_dir_all(&dir);
}
