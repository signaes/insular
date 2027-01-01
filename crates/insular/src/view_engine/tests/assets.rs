use std::collections::BTreeMap;

use crate::view_engine::ViewEngine;

use super::{temp_root, write};

#[test]
fn component_assets_returns_sibling_paths() {
    let root = temp_root();
    write(root.join("components/card.html"), "<div></div>");
    write(root.join("components/card.css"), ".card{}");
    write(root.join("components/card.js"), "export {};");

    let engine = ViewEngine::load(&root).unwrap();
    let assets = engine.component_assets("card").unwrap();

    assert_eq!(assets.css, Some(root.join("components/card.css")));
    assert_eq!(assets.js, Some(root.join("components/card.js")));

    let link = assets.link_tag(|p| {
        format!(
            "/assets/{}",
            p.strip_prefix(&root).unwrap().to_string_lossy()
        )
    });
    assert_eq!(
        link,
        Some(r#"<link rel="stylesheet" href="/assets/components/card.css">"#.to_string())
    );
}

#[test]
fn component_assets_returns_typescript_source_for_ts_only_component() {
    let root = temp_root();
    write(root.join("components/card.html"), "<div></div>");
    write(
        root.join("components/card.ts"),
        "export const x: number = 1;",
    );

    let engine = ViewEngine::load(&root).unwrap();
    let entry = engine.components().get("card").unwrap();
    assert_eq!(
        entry.script,
        Some(crate::runtime::component_assets::SiblingJs::TypeScript(
            root.join("components/card.ts")
        ))
    );

    let assets = engine.component_assets("card").unwrap();
    assert_eq!(assets.css, None);
    assert_eq!(assets.js, Some(root.join("components/card.ts")));
}

#[test]
fn island_view_js_generates_view_module() {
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
    engine
        .render_page_with_metadata("index", &BTreeMap::new(), None)
        .unwrap();
    let js = engine.island_view_js("counter").unwrap();

    assert!(js.contains("export default function view"));
}

#[test]
fn island_assets_returns_sibling_paths_for_island() {
    let root = temp_root();
    write(root.join("components/counter.html"), "<span></span>");
    write(root.join("components/counter.css"), ".counter{}");
    write(root.join("components/counter.js"), "export {}");

    let engine = ViewEngine::load(&root).unwrap();
    let assets = engine.island_assets("counter").unwrap();

    assert_eq!(assets.css, Some(root.join("components/counter.css")));
    assert_eq!(assets.js, Some(root.join("components/counter.js")));
}

#[test]
fn salt_bundle_includes_used_action() {
    let root = temp_root();
    write(
        root.join("pages/index.html"),
        r#"<button @click="toggle('.menu', 'open')">Toggle</button>"#,
    );

    let engine = ViewEngine::load(&root).unwrap();
    let (_, meta) = engine
        .render_page_with_metadata("index", &BTreeMap::new(), None)
        .unwrap();
    let bundle = engine.salt_bundle(&meta.salt);

    assert!(bundle.contains("function toggle"));
}

#[test]
fn island_view_js_uses_configured_motion_style_mode() {
    let root = temp_root();
    write(
        root.join("components/badge/badge.html"),
        r#"<link rel="insular-import" href="insular:motion"><motion initial="{{ { opacity: 0 } }}">Hi</motion>"#,
    );
    let engine = ViewEngine::load(&root).unwrap();
    let default_js = engine.island_view_js("badge").unwrap();
    assert!(default_js.contains("motionVNode("), "{default_js}");
    assert!(!default_js.contains("\"inline\""), "{default_js}");

    let inline_root = temp_root();
    write(
        inline_root.join("insular.json"),
        r#"{"motion":{"styles":"inline"}}"#,
    );
    write(
        inline_root.join("components/badge/badge.html"),
        r#"<link rel="insular-import" href="insular:motion"><motion initial="{{ { opacity: 0 } }}">Hi</motion>"#,
    );
    let inline_engine = ViewEngine::load(&inline_root).unwrap();
    let inline_js = inline_engine.island_view_js("badge").unwrap();
    assert!(inline_js.contains(", \"inline\")"), "{inline_js}");
}
