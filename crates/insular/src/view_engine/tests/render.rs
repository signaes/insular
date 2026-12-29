use std::collections::BTreeMap;
use std::fs;

use crate::view_engine::{ViewEngine, ViewEngineError};

use super::{props, temp_root, write};

#[test]
fn loads_components_and_renders_by_tag() {
    let root = temp_root();
    write(
        root.join("components/card.html"),
        "<div class=\"card\">{{ title }}</div>",
    );

    let engine = ViewEngine::load(&root).unwrap();
    let html = engine
        .render("card", &props(r#"{"title":"Hello"}"#))
        .unwrap();

    assert_eq!(html, r#"<div class="card">Hello</div>"#);
}

#[test]
fn render_errors_on_unknown_component() {
    let root = temp_root();
    fs::create_dir_all(root.join("components")).unwrap();

    let engine = ViewEngine::load(&root).unwrap();
    let err = engine.render("missing", &BTreeMap::new()).unwrap_err();

    assert_eq!(
        err,
        ViewEngineError::NotFound {
            kind: "component",
            name: "missing".to_string(),
        }
    );
}

#[test]
fn render_file_resolves_imports_relative_to_file() {
    let root = temp_root();
    write(
        root.join("components/card.html"),
        "<span>{{ label }}</span>",
    );
    write(
        root.join("views/panel.html"),
        r#"<link rel="insular-import" href="../components/card.html"><card label="Hi"></card>"#,
    );

    let engine = ViewEngine::load(&root).unwrap();
    let html = engine
        .render_file(&root.join("views/panel.html"), &BTreeMap::new())
        .unwrap();

    assert_eq!(html, "<span data-insular-component=\"card\">Hi</span>");
}

#[test]
fn render_uses_global_aliases_from_config() {
    let root = temp_root();
    write(
        root.join("components/button.html"),
        "<button>{{ label }}</button>",
    );
    write(
        root.join("insular.json"),
        r#"{"aliases":{"btn":"./components/button.html"}}"#,
    );
    write(
        root.join("components/wrapper.html"),
        r#"<link rel="insular-import" href="btn"><btn label="Go"></btn>"#,
    );

    let engine = ViewEngine::load(&root).unwrap();
    let html = engine.render("wrapper", &BTreeMap::new()).unwrap();

    assert_eq!(html, "<button data-insular-component=\"btn\">Go</button>");
}

#[test]
fn discovers_and_renders_svg_component() {
    let root = temp_root();
    write(
        root.join("components/icons/arrow.svg"),
        r#"<svg viewBox="0 0 24 24"><path d="M0 0"/></svg>"#,
    );
    write(
        root.join("views/panel.html"),
        r#"<link rel="insular-import" href="../components/icons/arrow.svg"><arrow class="extra"></arrow>"#,
    );

    let engine = ViewEngine::load(&root).unwrap();
    assert!(engine.components().contains_key("arrow"));
    assert_eq!(
        engine.components()["arrow"].html_path,
        root.join("components/icons/arrow.svg")
    );

    let html = engine.render("arrow", &BTreeMap::new()).unwrap();
    assert!(html.contains(r#"viewBox="0 0 24 24""#), "{html}");
    assert!(html.contains(r#"<path d="M0 0"></path>"#), "{html}");

    let page = engine
        .render_file(&root.join("views/panel.html"), &BTreeMap::new())
        .unwrap();
    assert!(page.contains(r#"class="extra""#), "{page}");
    assert!(page.contains(r#"data-insular-component="arrow""#), "{page}");

    let _ = fs::remove_dir_all(&root);
}
