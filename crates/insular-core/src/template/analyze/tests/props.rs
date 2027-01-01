//! Tests for sidecar-derived prop schema checking during analysis.

use super::*;
use crate::template::prop_schema::{ComponentProp, ComponentPropKind, ComponentProps};

fn schema(props: Vec<ComponentProp>) -> ComponentProps {
    ComponentProps::new(props)
}

fn prop(name: &str, optional: bool, type_text: &str, kind: ComponentPropKind) -> ComponentProp {
    ComponentProp {
        name: name.to_string(),
        optional,
        type_text: type_text.to_string(),
        kind,
    }
}

fn analyze_page_with_schema(page: &str, schema: ComponentProps) -> Result<Template, TemplateError> {
    let dir = make_temp();
    write_file(
        &dir,
        "card.html",
        "<article>{{ label }}<slot></slot></article>",
    );
    let page_path = dir.join("page.html");
    write_file(&dir, "page.html", page);
    let aliases = Aliases::new()
        .with_precompiled(
            dir.join("card.html"),
            "<article>{{ label }}<slot></slot></article>",
        )
        .with_prop_schema(dir.join("card.html"), schema);
    let result = analyze_with_aliases(page, &page_path, &aliases);
    let _ = std::fs::remove_dir_all(&dir);
    result
}

#[test]
fn valid_sidecar_props_pass_with_dynamic_and_forwarded_attributes() {
    let schema = schema(vec![
        prop("label", false, "string", ComponentPropKind::String),
        prop(
            "tone",
            true,
            r#""neutral" | "accent""#,
            ComponentPropKind::StringLiterals(vec!["neutral".to_string(), "accent".to_string()]),
        ),
        prop("count", true, "number", ComponentPropKind::Number),
        prop("disabled", true, "boolean", ComponentPropKind::Boolean),
        prop("extra", true, "unknown", ComponentPropKind::Any),
    ]);
    let page = r#"<link rel="insular-import" href="./card.html">
<card label="Hi" tone="accent" count="-2" disabled class="x" data-id="1" aria-label="z" extra="{{ value }}"></card>"#;
    assert!(
        analyze_page_with_schema(page, schema).is_ok(),
        "valid sidecar props should pass"
    );
}

#[test]
fn sidecar_props_report_unknown_missing_and_type_mismatches_together() {
    let schema = schema(vec![
        prop("label", false, "string", ComponentPropKind::String),
        prop(
            "tone",
            true,
            r#""neutral" | "accent""#,
            ComponentPropKind::StringLiterals(vec!["neutral".to_string(), "accent".to_string()]),
        ),
        prop("count", true, "number", ComponentPropKind::Number),
        prop("disabled", true, "boolean", ComponentPropKind::Boolean),
        prop("title", false, "string", ComponentPropKind::String),
    ]);
    let page = r#"<link rel="insular-import" href="./card.html">
<card label="" tone="loud" count="many" disabled="yes" bogus="1"></card>"#;
    let err = analyze_page_with_schema(page, schema).unwrap_err();
    let messages: Vec<&str> = err.diagnostics.iter().map(|d| d.message.as_str()).collect();
    for expected in [
        "prop `label` must not be empty",
        "prop `tone` must be one of neutral, accent; got \"loud\"",
        "prop `count` must be a number; got \"many\"",
        "prop `disabled` must be a boolean; got \"yes\"",
        "unknown prop `bogus` on component `<card>`",
        "missing required prop `title` on component `<card>`",
    ] {
        assert!(
            messages.iter().any(|message| message.contains(expected)),
            "missing diagnostic `{expected}` in {messages:?}"
        );
    }
    assert_eq!(err.diagnostics.len(), 6);
    assert!(
        err.diagnostics
            .iter()
            .all(|d| d.path.ends_with("page.html") && d.line >= 1 && d.column >= 1)
    );
}

#[test]
fn empty_sidecar_schema_rejects_every_attribute() {
    let page = r#"<link rel="insular-import" href="./card.html"><card label="Hi"></card>"#;
    let err = analyze_page_with_schema(page, schema(Vec::new())).unwrap_err();
    assert_eq!(err.diagnostics.len(), 1);
    assert!(
        err.diagnostics[0]
            .message
            .contains("unknown prop `label` on component `<card>`"),
        "{:?}",
        err.diagnostics
    );
}

#[test]
fn sidecar_names_match_kebab_case_attributes_after_normalization() {
    let schema = schema(vec![prop(
        "my_prop",
        false,
        "string",
        ComponentPropKind::String,
    )]);
    let page = r#"<link rel="insular-import" href="./card.html"><card my-prop="Hi"></card>"#;
    assert!(analyze_page_with_schema(page, schema.clone()).is_ok());

    let err = analyze_page_with_schema(
        r#"<link rel="insular-import" href="./card.html"><card other="Hi"></card>"#,
        schema,
    )
    .unwrap_err();
    assert!(
        err.diagnostics[0].message.contains("unknown prop `other`"),
        "{:?}",
        err.diagnostics
    );
}

#[test]
fn absent_sidecar_keeps_component_props_permissive() {
    let dir = make_temp();
    write_file(&dir, "card.html", "<article>{{ anything }}</article>");
    let page =
        r#"<link rel="insular-import" href="./card.html"><card anything="x" whatever="y"></card>"#;
    write_file(&dir, "page.html", page);
    let template = analyze_with_aliases(page, &dir.join("page.html"), &Aliases::new()).unwrap();
    assert_eq!(template.roots.len(), 1);
    assert!(matches!(template.roots[0], Node::Component(_)));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn aliases_store_prop_schemas_by_path() {
    let aliases = Aliases::new().with_prop_schema(
        "virtual/card.html",
        schema(vec![prop(
            "label",
            false,
            "string",
            ComponentPropKind::String,
        )]),
    );
    assert!(
        aliases
            .prop_schema(Path::new("virtual/card.html"))
            .is_some()
    );
    assert!(
        aliases
            .prop_schema(Path::new("virtual/other.html"))
            .is_none()
    );
    assert_eq!(
        aliases
            .prop_schema(Path::new("virtual/card.html"))
            .unwrap()
            .props()
            .len(),
        1
    );
}
