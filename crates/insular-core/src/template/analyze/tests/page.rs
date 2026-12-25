//! Tests for page-mode analysis and named slot extraction.

use super::*;

#[test]
fn page_mode_extracts_top_level_named_slots() {
    let page = analyze_page(
        "<template slot=\"aside\"><p>Aside</p></template><h1>Home</h1>",
        Path::new("page.html"),
    )
    .unwrap();

    assert!(page.named_slots.contains_key("aside"));
    assert_eq!(page.named_slots["aside"].len(), 1);
    assert_eq!(page.template.props(), Vec::<String>::new());
}

#[test]
fn page_mode_ignores_slots_inside_literal_code() {
    let page = analyze_page(
        "<pre><code><slot></slot></code></pre>",
        Path::new("page.html"),
    )
    .unwrap();

    assert_eq!(page.template.analyzed().roots.len(), 1);
}

#[test]
fn page_mode_rejects_top_level_slot() {
    let err = analyze_page("<slot></slot>", Path::new("page.html")).unwrap_err();
    assert!(err.to_string().contains("pages cannot contain `<slot>`"));
}

#[test]
fn page_mode_renders_named_slot_nodes_with_props_and_context() {
    use mrk::Renderable;

    let page = analyze_page(
        r#"<template slot="aside"><p>{{ title }}</p></template><h1>Home</h1>"#,
        Path::new("page.html"),
    )
    .unwrap();
    let props = crate::Props::from([("title".to_string(), crate::Value::from("Hi"))]);

    let nodes = page.named_slot_nodes("aside", &props);
    let rendered: String = nodes.iter().map(mrk::Node::render).collect();
    assert_eq!(rendered, "<p>Hi</p>");

    let ctx = crate::template::render::Context::default();
    let nodes = page.named_slot_nodes_with_context("aside", &props, &ctx);
    assert_eq!(nodes.len(), 1);
    assert!(page.named_slot_nodes("missing", &props).is_empty());
}

#[test]
fn page_mode_reports_parse_errors() {
    let err = analyze_page("<!doctype html><!doctype html>", Path::new("page.html")).unwrap_err();
    assert!(err.to_string().contains("doctype"));
    assert!(err.to_string().starts_with("page.html:1:"));
}

#[test]
fn page_mode_allows_imports_and_components_without_slots() {
    let dir = make_temp();
    write_file(
        &dir,
        "card.html",
        r#"<article><slot></slot><footer><slot name="footer"></slot></footer></article>"#,
    );
    write_file(
        &dir,
        "page.html",
        r#"<link rel="insular-import" href="./card.html"><card></card>"#,
    );

    let page = analyze_page(
        &std::fs::read_to_string(dir.join("page.html")).unwrap(),
        &dir.join("page.html"),
    )
    .unwrap();
    assert_eq!(page.template.analyzed().roots.len(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn page_mode_rejects_slots_nested_in_elements_and_named_slots() {
    let err = analyze_page("<div><slot></slot></div>", Path::new("page.html")).unwrap_err();
    assert!(err.to_string().contains("pages cannot contain `<slot>`"));

    let err = analyze_page(
        r#"<template slot="aside"><slot></slot></template>"#,
        Path::new("page.html"),
    )
    .unwrap_err();
    assert!(err.to_string().contains("pages cannot contain `<slot>`"));
}

#[test]
fn page_mode_rejects_slots_inside_component_slot_content() {
    let dir = make_temp();
    write_file(
        &dir,
        "card.html",
        r#"<article><slot></slot><footer><slot name="footer"></slot></footer></article>"#,
    );
    write_file(
        &dir,
        "page.html",
        r#"<link rel="insular-import" href="./card.html"><card><slot></slot></card>"#,
    );
    let err = analyze_page(
        &std::fs::read_to_string(dir.join("page.html")).unwrap(),
        &dir.join("page.html"),
    )
    .unwrap_err();
    assert!(err.to_string().contains("pages cannot contain `<slot>`"));

    write_file(
        &dir,
        "page.html",
        r#"<link rel="insular-import" href="./card.html"><card><template slot="footer"><slot></slot></template></card>"#,
    );
    let err = analyze_page(
        &std::fs::read_to_string(dir.join("page.html")).unwrap(),
        &dir.join("page.html"),
    )
    .unwrap_err();
    assert!(err.to_string().contains("pages cannot contain `<slot>`"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn page_mode_ignores_non_element_nodes_when_extracting_slots() {
    let page = analyze_page(
        "Hello<!-- note --><template slot=\"aside\"><p>Aside</p></template>",
        Path::new("page.html"),
    )
    .unwrap();
    assert!(page.named_slots.contains_key("aside"));
}

#[test]
fn page_mode_keeps_fragment_templates() {
    let page = analyze_page(
        "<template><p>One</p><p>Two</p></template>",
        Path::new("page.html"),
    )
    .unwrap();

    assert!(page.named_slots.is_empty());
    assert_eq!(page.template.props().len(), 0);
}
