use std::collections::BTreeMap;

use crate::view_engine::ViewEngine;

use super::{temp_root, write};

#[test]
fn render_with_metadata_reports_island() {
    let root = temp_root();
    write(
        root.join("components/counter.html"),
        "<span>{{ count }}</span>",
    );
    write(
        root.join("components/counter.js"),
        "export function init() {}",
    );
    write(
        root.join("pages/index.html"),
        r#"<link rel="insular-import" href="../components/counter.html"><counter :island="counter" count="{{ 0 }}"></counter>"#,
    );

    let engine = ViewEngine::load(&root).unwrap();
    let (html, meta) = engine
        .render_page_with_metadata("index", &BTreeMap::new(), None)
        .unwrap();

    assert!(html.contains("data-insular-island=\"counter\""));
    assert!(meta.islands.contains("counter"));
    assert!(meta.salt.is_empty());
}

#[test]
fn render_with_metadata_reports_salt() {
    let root = temp_root();
    write(
        root.join("pages/index.html"),
        r#"<button @click="toggle('.menu', 'open')">Toggle</button><div class="menu"></div>"#,
    );

    let engine = ViewEngine::load(&root).unwrap();
    let (html, meta) = engine
        .render_page_with_metadata("index", &BTreeMap::new(), None)
        .unwrap();

    assert!(html.contains("data-insular-salt-click"));
    assert!(meta.salt.actions.contains("toggle"));
    assert!(meta.islands.is_empty());
}

#[test]
fn render_nodes_with_metadata_returns_nodes_and_metadata() {
    let root = temp_root();
    write(
        root.join("pages/index.html"),
        r#"<button @click="show('.menu')">Show</button>"#,
    );

    let engine = ViewEngine::load(&root).unwrap();
    let (nodes, meta) = engine
        .render_page_nodes_with_metadata("index", &BTreeMap::new(), None)
        .unwrap();

    assert!(!nodes.is_empty());
    assert!(meta.salt.actions.contains("show"));
}
