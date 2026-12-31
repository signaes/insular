use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use crate::runtime::config::UrlStyle;
use crate::runtime::index::{ContentEntry, SiteIndex};
use crate::view_engine::collections::parse_collections;
use crate::view_engine::{ComponentAssets, RenderMetadata, SaltUsage, ViewEngine, ViewEngineError};

use super::{props, temp_root, write};

fn write_bytes(path: &std::path::Path, bytes: &[u8]) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, bytes).unwrap();
}

#[test]
fn view_engine_accessors_expose_loaded_state() {
    let root = temp_root();
    write(root.join("components/card.html"), "<div></div>");
    write(root.join("pages/index.html"), "<p>Hi</p>");
    write(root.join("layouts/base.html"), "<main><slot></slot></main>");
    write(root.join("data/nav.json"), r#"{"x":1}"#);
    write(root.join("collections/blog/a.json"), r#"{"title":"A"}"#);
    write(root.join("content/blog/post.md"), "# Post\n");
    write(
        root.join("insular.json"),
        r#"{"aliases":{"btn":"./components/card.html"},"layout":"base"}"#,
    );

    let engine = ViewEngine::load(&root).unwrap();
    assert_eq!(engine.root(), root.as_path());
    assert!(engine.config().aliases.contains_key("btn"));
    assert!(engine.components().contains_key("card"));
    assert!(
        engine
            .pages()
            .contains_key(&PathBuf::from("pages/index.html"))
    );
    assert!(engine.layouts().contains_key("base"));
    assert!(engine.data().contains_key("nav"));
    assert!(engine.collections().contains_key("blog"));
    assert!(
        engine
            .content()
            .contains_key(&PathBuf::from("content/blog/post.md"))
    );
}

#[test]
fn render_metadata_merge_unions_islands_and_salt_usage() {
    let mut left = RenderMetadata::default();
    left.islands.insert("a".to_string());
    left.salt.actions.insert("toggle".to_string());
    left.salt.modifiers.insert("prevent".to_string());
    left.salt.scopes.insert("parent".to_string());

    let mut right = RenderMetadata::default();
    right.islands.insert("b".to_string());
    right.salt.actions.insert("show".to_string());
    right.salt.modifiers.insert("stop".to_string());
    right.salt.scopes.insert("closest".to_string());
    right.salt.bridge_links = true;
    right.salt.bridge_stream = true;

    left.merge(&right);
    assert!(left.salt.bridge_links);
    assert!(left.salt.bridge_stream);
    assert_eq!(
        left.islands,
        ["a".to_string(), "b".to_string()].into_iter().collect()
    );
    assert_eq!(
        left.salt.actions,
        ["show".to_string(), "toggle".to_string()]
            .into_iter()
            .collect()
    );
    assert_eq!(
        left.salt.modifiers,
        ["prevent".to_string(), "stop".to_string()]
            .into_iter()
            .collect()
    );
    assert_eq!(
        left.salt.scopes,
        ["closest".to_string(), "parent".to_string()]
            .into_iter()
            .collect()
    );

    left.motion
        .features
        .insert(crate::runtime::motion_assets::MotionFeature::Tween);
    right
        .motion
        .features
        .insert(crate::runtime::motion_assets::MotionFeature::Spring);
    left.merge(&right);
    assert_eq!(
        left.motion.features,
        std::collections::BTreeSet::from([
            crate::runtime::motion_assets::MotionFeature::Tween,
            crate::runtime::motion_assets::MotionFeature::Spring,
        ])
    );
}

#[test]
fn render_page_nodes_and_with_metadata_return_nodes() {
    let root = temp_root();
    write(root.join("pages/index.html"), "<p>{{ title }}</p>");

    let engine = ViewEngine::load(&root).unwrap();
    let nodes = engine
        .render_page_nodes("index", &props(r#"{"title":"Hi"}"#), None)
        .unwrap();
    assert_eq!(crate::render_nodes(&nodes), "<p>Hi</p>");

    let (nodes, meta) = engine
        .render_page_nodes_with_metadata("index", &props(r#"{"title":"Hi"}"#), None)
        .unwrap();
    assert_eq!(crate::render_nodes(&nodes), "<p>Hi</p>");
    assert_eq!(meta, RenderMetadata::default());
}

#[test]
fn render_page_errors_on_missing_page_and_unreadable_page() {
    let root = temp_root();
    fs::create_dir_all(root.join("pages")).unwrap();
    let engine = ViewEngine::load(&root).unwrap();

    let err = engine
        .render_page_nodes("missing", &BTreeMap::new(), None)
        .unwrap_err();
    assert_eq!(
        err,
        ViewEngineError::NotFound {
            kind: "page",
            name: "missing".to_string(),
        }
    );

    write_bytes(&root.join("pages/bad.html"), &[0xff, 0xfe]);
    let engine = ViewEngine::load(&root).unwrap();
    let err = engine
        .render_page("bad", &BTreeMap::new(), None)
        .unwrap_err();
    assert!(err.to_string().contains("cannot read page"), "{err}");
}

#[test]
fn render_page_rejects_template_errors_and_orphan_slots() {
    let root = temp_root();
    write(root.join("pages/bad.html"), r#"<div :unknown="x"></div>"#);
    write(
        root.join("pages/slots.html"),
        r#"<template slot="header"><span>H</span></template><p>Body</p>"#,
    );

    let engine = ViewEngine::load(&root).unwrap();
    assert!(matches!(
        engine
            .render_page("bad", &BTreeMap::new(), None)
            .unwrap_err(),
        ViewEngineError::Template(_)
    ));

    let err = engine
        .render_page("slots", &BTreeMap::new(), None)
        .unwrap_err();
    assert!(err.to_string().contains("no layout is selected"), "{err}");
}

#[test]
fn render_page_reports_missing_and_invalid_layout() {
    let root = temp_root();
    write(root.join("pages/index.html"), "<p>Hi</p>");
    write(root.join("insular.json"), r#"{"layout":"missing"}"#);
    let engine = ViewEngine::load(&root).unwrap();
    let err = engine
        .render_page("index", &BTreeMap::new(), None)
        .unwrap_err();
    assert!(
        err.to_string().contains("missing layout `missing`"),
        "{err}"
    );

    write(root.join("layouts/bad.html"), r#"<div :unknown="x"></div>"#);
    let err = engine
        .render_page("index", &BTreeMap::new(), Some(Some("bad")))
        .unwrap_err();
    assert!(err.to_string().contains("missing layout `bad`"), "{err}");
}

#[test]
fn render_page_reports_sidecar_errors_and_rejects_reserved_props() {
    let root = temp_root();
    write(root.join("pages/index.html"), "<p>Hi</p>");
    write(root.join("pages/index.json"), "{not json");
    let engine = ViewEngine::load(&root).unwrap();
    let err = engine
        .render_page("index", &BTreeMap::new(), None)
        .unwrap_err();
    assert!(err.to_string().contains("JSON error"), "{err}");

    write(root.join("pages/index.json"), "{}");
    let mut caller = BTreeMap::new();
    caller.insert("site".to_string(), crate::Value::Null);
    let err = engine.render_page("index", &caller, None).unwrap_err();
    assert!(
        err.to_string().contains("reserved prop name `site`"),
        "{err}"
    );
}

#[test]
fn render_component_variants_and_errors() {
    let root = temp_root();
    write(root.join("components/card.html"), "<div>{{ title }}</div>");
    write(
        root.join("components/bad.html"),
        r#"<div :unknown="x"></div>"#,
    );
    let engine = ViewEngine::load(&root).unwrap();
    let props = props(r#"{"title":"Hi"}"#);

    assert_eq!(engine.render_nodes("card", &props).unwrap().len(), 1);
    assert_eq!(
        engine.render_with_metadata("card", &props).unwrap().0,
        "<div>Hi</div>"
    );
    assert_eq!(
        engine
            .render_nodes_with_metadata("card", &props)
            .unwrap()
            .0
            .len(),
        1
    );
    assert_eq!(engine.render("card", &props).unwrap(), "<div>Hi</div>");
    assert!(matches!(
        engine.render("bad", &BTreeMap::new()).unwrap_err(),
        ViewEngineError::Template(_)
    ));
}

#[test]
fn render_file_variants_return_nodes_and_metadata() {
    let root = temp_root();
    write(root.join("views/panel.html"), "<p>{{ label }}</p>");
    let path = root.join("views/panel.html");
    let props = props(r#"{"label":"Hi"}"#);
    let engine = ViewEngine::load(&root).unwrap();

    assert_eq!(engine.render_file_nodes(&path, &props).unwrap().len(), 1);
    assert_eq!(
        engine.render_file_with_metadata(&path, &props).unwrap().0,
        "<p>Hi</p>"
    );
    assert_eq!(
        engine
            .render_file_nodes_with_metadata(&path, &props)
            .unwrap()
            .0
            .len(),
        1
    );
}

#[test]
fn render_content_variants_and_sidecar_errors() {
    let root = temp_root();
    write(root.join("content/post.md"), "# Post\n");
    write(root.join("content/badjson.md"), "# Post\n");
    write(root.join("content/badjson.json"), "{bad");
    write(root.join("content/notobj.md"), "# Post\n");
    write(root.join("content/notobj.json"), "[1]");
    write(root.join("content/doctype.md"), "<!DOCTYPE html>\n");
    write(root.join("content/empty.md"), "# Empty\n");
    write(root.join("content/empty.json"), r#"{"layout":null}"#);
    write(root.join("content/numlayout.md"), "# Num\n");
    write(root.join("content/numlayout.json"), r#"{"layout":5}"#);
    write(root.join("insular.json"), r#"{"layout":"missing"}"#);

    let engine = ViewEngine::load(&root).unwrap();

    let nodes = engine
        .render_content_nodes("post", &BTreeMap::new(), Some(None))
        .unwrap();
    assert_eq!(crate::render_nodes(&nodes), "<h1>Post</h1>\n");
    let (html, _) = engine
        .render_content_with_metadata("post", &BTreeMap::new(), Some(None))
        .unwrap();
    assert_eq!(html, "<h1>Post</h1>\n");
    let (nodes, _) = engine
        .render_content_nodes_with_metadata("post", &BTreeMap::new(), Some(None))
        .unwrap();
    assert_eq!(crate::render_nodes(&nodes), "<h1>Post</h1>\n");

    for (name, expected) in [
        ("badjson", "content sidecar JSON error"),
        ("notobj", "content sidecar must be a JSON object"),
        ("doctype", "markdown HTML error"),
        ("post", "missing layout `missing`"),
    ] {
        let err = engine
            .render_content(name, &BTreeMap::new(), None)
            .unwrap_err();
        assert!(err.to_string().contains(expected), "{name}: {err}");
    }

    assert_eq!(
        engine
            .render_content("empty", &BTreeMap::new(), None)
            .unwrap(),
        "<h1>Empty</h1>\n"
    );
    assert_eq!(
        engine
            .render_content("numlayout", &BTreeMap::new(), None)
            .unwrap(),
        "<h1>Num</h1>\n"
    );
}

#[test]
fn render_content_reports_read_and_parse_errors() {
    let root = temp_root();
    write(root.join("content/post.md"), "# Post\n");
    let engine = ViewEngine::load(&root).unwrap();

    write_bytes(&root.join("content/post.md"), &[0xff]);
    let err = engine
        .render_content("post", &BTreeMap::new(), Some(None))
        .unwrap_err();
    assert!(
        err.to_string().contains("cannot read content page"),
        "{err}"
    );

    write(
        root.join("content/post.md"),
        "---\nlayout: [\n---\n\nBody\n",
    );
    let err = engine
        .render_content("post", &BTreeMap::new(), Some(None))
        .unwrap_err();
    assert!(
        err.to_string().contains("invalid YAML frontmatter"),
        "{err}"
    );
}

#[test]
fn render_content_accepts_caller_props_and_rejects_reserved() {
    let root = temp_root();
    write(root.join("content/post.md"), "# Post\n");
    write(root.join("content/post.json"), r#"{"site":"bad"}"#);
    let engine = ViewEngine::load(&root).unwrap();

    let err = engine
        .render_content("post", &BTreeMap::new(), Some(None))
        .unwrap_err();
    assert!(
        err.to_string().contains("reserved prop name `site`"),
        "{err}"
    );

    write(root.join("content/post.json"), "{}");
    let engine = ViewEngine::load(&root).unwrap();
    let mut caller = BTreeMap::new();
    caller.insert("extra".to_string(), crate::Value::from("x"));
    engine.render_content("post", &caller, Some(None)).unwrap();
    let mut props = caller.clone();
    props.insert("page".to_string(), crate::Value::Null);
    let err = engine
        .render_content("post", &props, Some(None))
        .unwrap_err();
    assert!(
        err.to_string().contains("reserved prop name `page`"),
        "{err}"
    );
}

#[test]
fn asset_helpers_cover_missing_tags_and_codegen_errors() {
    let root = temp_root();
    write(root.join("components/card.html"), "<div></div>");
    write(root.join("components/two.html"), "<div></div><span></span>");
    let engine = ViewEngine::load(&root).unwrap();

    assert!(matches!(
        engine.component_assets("missing").unwrap_err(),
        ViewEngineError::NotFound {
            kind: "component",
            ..
        }
    ));
    assert!(matches!(
        engine.island_view_js("missing").unwrap_err(),
        ViewEngineError::NotFound {
            kind: "component",
            ..
        }
    ));
    assert!(matches!(
        engine.island_assets("missing").unwrap_err(),
        ViewEngineError::NotFound {
            kind: "component",
            ..
        }
    ));
    assert!(matches!(
        engine.island_view_js("two").unwrap_err(),
        ViewEngineError::JsCodegen(_)
    ));

    let assets = ComponentAssets {
        css: None,
        js: Some(PathBuf::from("x.js")),
    };
    assert_eq!(assets.link_tag(|_| "/x".to_string()), None);
    assert_eq!(
        assets.script_tag(|_| "/x.js".to_string()),
        Some(r#"<script type="module" src="/x.js"></script>"#.to_string())
    );
    let no_js = ComponentAssets {
        css: None,
        js: None,
    };
    assert_eq!(no_js.script_tag(|_| "/x.js".to_string()), None);
}

#[test]
fn salt_bundle_generates_from_usage() {
    let root = temp_root();
    let engine = ViewEngine::load(&root).unwrap();
    let mut usage = SaltUsage::default();
    usage.actions.insert("toggle".to_string());
    assert!(engine.salt_bundle(&usage).contains("function toggle"));
    assert!(engine.salt_bundle(&SaltUsage::default()).is_empty());
}

#[test]
fn motion_bundle_generates_from_usage() {
    let root = temp_root();
    let engine = ViewEngine::load(&root).unwrap();
    let mut usage = crate::runtime::motion_assets::MotionUsage::default();
    usage
        .features
        .insert(crate::runtime::motion_assets::MotionFeature::Tween);
    assert!(
        engine
            .motion_bundle(&usage)
            .contains("function mountMotion")
    );
    assert!(
        engine
            .motion_bundle(&crate::runtime::motion_assets::MotionUsage::default())
            .is_empty()
    );
}

#[test]
fn parse_collections_reports_bad_records_and_skips_parentless_content() {
    let root = temp_root();
    let mut index = SiteIndex::default();
    index.collections.insert(
        "bad".to_string(),
        BTreeMap::from([(PathBuf::from("collections/bad/a.json"), "{bad".to_string())]),
    );
    let err = parse_collections(&root, &index, UrlStyle::Pretty, &crate::Value::Null).unwrap_err();
    assert!(
        err.to_string().contains("collection record JSON error"),
        "{err}"
    );

    index.collections.insert(
        "bad".to_string(),
        BTreeMap::from([(PathBuf::from("collections/bad/a.json"), "[]".to_string())]),
    );
    let err = parse_collections(&root, &index, UrlStyle::Pretty, &crate::Value::Null).unwrap_err();
    assert!(err.to_string().contains("must be a JSON object"), "{err}");

    let mut content_index = SiteIndex::default();
    content_index.content.insert(
        PathBuf::from("orphan.md"),
        ContentEntry {
            md_path: root.join("orphan.md"),
            sidecar: None,
        },
    );
    let collections =
        parse_collections(&root, &content_index, UrlStyle::Pretty, &crate::Value::Null).unwrap();
    assert!(collections.is_empty());

    write_bytes(&root.join("content/blog/bad.md"), &[0xff]);
    let mut bad_md = SiteIndex::default();
    bad_md.content.insert(
        PathBuf::from("content/blog/bad.md"),
        ContentEntry {
            md_path: root.join("content/blog/bad.md"),
            sidecar: None,
        },
    );
    let err = parse_collections(&root, &bad_md, UrlStyle::Pretty, &crate::Value::Null).unwrap_err();
    assert!(err.to_string().contains("cannot read markdown"), "{err}");

    write(
        root.join("content/blog/malformed.md"),
        "---\nlayout: [\n---\n\nx\n",
    );
    let mut bad_front = SiteIndex::default();
    bad_front.content.insert(
        PathBuf::from("content/blog/malformed.md"),
        ContentEntry {
            md_path: root.join("content/blog/malformed.md"),
            sidecar: None,
        },
    );
    let err =
        parse_collections(&root, &bad_front, UrlStyle::Pretty, &crate::Value::Null).unwrap_err();
    assert!(
        err.to_string().contains("invalid YAML frontmatter"),
        "{err}"
    );
}
