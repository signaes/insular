//! Tests for salt binding attribute rendering.

use std::collections::BTreeMap;

use crate::template::ast::AnalyzedSlots;

use super::super::render;
use super::render_string;

#[test]
fn salt_binding_renders_as_data_attribute_json() {
    let template = crate::template::analyze::analyze(
        r#"<button @click.prevent-default="toggle('.menu', 'open')">Menu</button>"#,
        std::path::Path::new("page.html"),
    )
    .unwrap();

    let output = render(&template, &BTreeMap::new(), &AnalyzedSlots::default());
    assert!(output.contains("data-insular-salt-click="));
    assert!(output.contains("prevent-default"));
    assert!(output.contains("toggle"));
    assert!(output.contains(".menu"));
    assert!(output.contains("open"));
}

#[test]
fn salt_dotted_action_renders_with_hyphenated_name() {
    let template = crate::template::analyze::analyze(
        r#"<button @click="get.component('/card', '#slot')">Load</button>"#,
        std::path::Path::new("page.html"),
    )
    .unwrap();

    let output = render(&template, &BTreeMap::new(), &AnalyzedSlots::default());
    assert!(output.contains("data-insular-salt-click="));
    assert!(output.contains("get-component"));
    assert!(output.contains("/card"));
    assert!(output.contains("#slot"));
}

#[test]
fn salt_binding_renders_filters_and_modifiers() {
    let output =
        render_string(r#"<button @keydown.prevent-default[esc,shift]="show('.x')">Menu</button>"#);
    assert!(output.contains("data-insular-salt-keydown="), "{output}");
    assert!(output.contains("esc"), "{output}");
    assert!(output.contains("shift"), "{output}");
    assert!(output.contains("prevent-default"), "{output}");
}

#[test]
fn salt_binding_without_action_renders_empty_action_list() {
    let output = render_string(r#"<button @click.prevent-default>Menu</button>"#);
    assert!(output.contains("&quot;a&quot;:[]"), "{output}");
}

#[test]
fn salt_arguments_render_arrays_objects_and_scopes() {
    let output =
        render_string(r#"<button @click="send(['a', 'b'], {'method': 'DELETE'})">Send</button>"#);
    assert!(
        output.contains("&quot;a&quot;:[&quot;send&quot;,[&quot;a&quot;,&quot;b&quot;]"),
        "{output}"
    );
    assert!(output.contains("method"), "{output}");
    assert!(output.contains("DELETE"), "{output}");

    let scope_cases = [
        (
            "toggle(scope('parent', '.menu'), 'open')",
            r#"{"_salt_scope":{"kind":"parent","selector":".menu"}}"#,
        ),
        (
            "toggle(scope('closest'), 'open')",
            r#"{"_salt_scope":{"kind":"closest"}}"#,
        ),
        (
            "toggle(scope('children', '.item'), 'open')",
            r#"{"_salt_scope":{"kind":"children","selector":".item"}}"#,
        ),
        (
            "toggle(scope('siblings'), 'open')",
            r#"{"_salt_scope":{"kind":"siblings"}}"#,
        ),
    ];

    for (action, expected) in scope_cases {
        let markup = format!(r#"<button @click="{action}">Go</button>"#);
        let output = render_string(&markup);
        let escaped = expected.replace('"', "&quot;");
        assert!(output.contains(&escaped), "{action}: {output}");
    }
}
