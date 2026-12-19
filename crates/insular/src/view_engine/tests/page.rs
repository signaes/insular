use std::collections::BTreeMap;

use crate::view_engine::{ViewEngine, ViewEngineError};

use super::{props, temp_root, write};

#[test]
fn render_page_without_layout() {
    let root = temp_root();
    write(
        root.join("pages/about.html"),
        "<h1>{{ title }}</h1><p>{{ page.url }}</p>",
    );

    let engine = ViewEngine::load(&root).unwrap();
    let html = engine
        .render_page("about", &props(r#"{"title":"About"}"#), None)
        .unwrap();

    assert_eq!(html, "<h1>About</h1><p>/about/</p>");
}

#[test]
fn render_page_with_layout() {
    let root = temp_root();
    write(root.join("layouts/base.html"), "<main><slot></slot></main>");
    write(root.join("pages/about.html"), "<h1>{{ title }}</h1>");
    write(root.join("insular.json"), r#"{"layout":"base"}"#);

    let engine = ViewEngine::load(&root).unwrap();
    let html = engine
        .render_page("about", &props(r#"{"title":"About"}"#), None)
        .unwrap();

    assert_eq!(html, "<main><h1>About</h1></main>");
}

#[test]
fn render_page_layout_override() {
    let root = temp_root();
    write(root.join("layouts/base.html"), "<main><slot></slot></main>");
    write(
        root.join("layouts/other.html"),
        "<article><slot></slot></article>",
    );
    write(root.join("pages/about.html"), "<h1>{{ title }}</h1>");
    write(root.join("insular.json"), r#"{"layout":"base"}"#);

    let engine = ViewEngine::load(&root).unwrap();
    let html = engine
        .render_page("about", &props(r#"{"title":"About"}"#), Some(Some("other")))
        .unwrap();

    assert_eq!(html, "<article><h1>About</h1></article>");
}

#[test]
fn render_page_layout_opt_out() {
    let root = temp_root();
    write(root.join("layouts/base.html"), "<main><slot></slot></main>");
    write(root.join("pages/about.html"), "<h1>{{ title }}</h1>");
    write(root.join("insular.json"), r#"{"layout":"base"}"#);

    let engine = ViewEngine::load(&root).unwrap();
    let html = engine
        .render_page("about", &props(r#"{"title":"About"}"#), Some(None))
        .unwrap();

    assert_eq!(html, "<h1>About</h1>");
}

#[test]
fn render_page_named_slots_fill_layout() {
    let root = temp_root();
    write(
        root.join("layouts/base.html"),
        "<header><slot name=\"header\"></slot></header><main><slot></slot></main>",
    );
    write(
        root.join("pages/about.html"),
        r#"<template slot="header"><span>Header</span></template><h1>{{ title }}</h1>"#,
    );
    write(root.join("insular.json"), r#"{"layout":"base"}"#);

    let engine = ViewEngine::load(&root).unwrap();
    let html = engine
        .render_page("about", &props(r#"{"title":"About"}"#), None)
        .unwrap();

    assert_eq!(
        html,
        "<header><span>Header</span></header><main><h1>About</h1></main>"
    );
}

#[test]
fn render_page_rejects_full_document_with_layout() {
    let root = temp_root();
    write(root.join("layouts/base.html"), "<main><slot></slot></main>");
    write(
        root.join("pages/about.html"),
        "<!DOCTYPE html><html><body><h1>Hi</h1></body></html>",
    );
    write(root.join("insular.json"), r#"{"layout":"base"}"#);

    let engine = ViewEngine::load(&root).unwrap();
    let err = engine
        .render_page("about", &BTreeMap::new(), None)
        .unwrap_err();

    assert!(matches!(err, ViewEngineError::Diagnostics(_)));
}

#[test]
fn data_available_in_render_page() {
    let root = temp_root();
    write(root.join("pages/index.html"), "<p>{{ nav.from }}</p>");
    write(root.join("data/nav.json"), r#"{"from":"data"}"#);

    let engine = ViewEngine::load(&root).unwrap();
    let html = engine.render_page("index", &BTreeMap::new(), None).unwrap();

    assert_eq!(html, "<p>data</p>");
}

#[test]
fn collections_available_in_render_page() {
    let root = temp_root();
    write(
        root.join("pages/index.html"),
        "<p>{{ collections.blog[0].title }}</p>",
    );
    write(root.join("collections/blog/a.json"), r#"{"title":"A"}"#);
    write(root.join("collections/blog/b.json"), r#"{"title":"B"}"#);

    let engine = ViewEngine::load(&root).unwrap();
    let html = engine.render_page("index", &BTreeMap::new(), None).unwrap();

    assert_eq!(html, "<p>A</p>");
}

#[test]
fn content_directory_becomes_collection() {
    let root = temp_root();
    write(
        root.join("pages/index.html"),
        "<p>{{ collections.blog[0].title }}</p>",
    );
    write(
        root.join("content/blog/hello.md"),
        "---\ntitle: Hello\n---\n\nBody.\n",
    );

    let engine = ViewEngine::load(&root).unwrap();
    let html = engine.render_page("index", &BTreeMap::new(), None).unwrap();

    assert_eq!(html, "<p>Hello</p>");
}
