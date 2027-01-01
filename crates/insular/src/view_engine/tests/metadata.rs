use std::collections::BTreeMap;

use crate::view_engine::{ViewEngine, metadata_from_html, metadata_from_nodes};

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
    assert!(meta.motion.is_empty());
}

#[test]
fn render_with_metadata_reports_motion() {
    let root = temp_root();
    write(
        root.join("pages/index.html"),
        r#"<link rel="insular-import" href="insular:motion"><motion initial="{{ { opacity: 0 } }}" animate="{{ { opacity: 1 } }}" while-hover="{{ { scale: 1.1 } }}" transition="{{ { type: 'spring' } }}">Hi</motion>"#,
    );

    let engine = ViewEngine::load(&root).unwrap();
    let (html, meta) = engine
        .render_page_with_metadata("index", &BTreeMap::new(), None)
        .unwrap();

    assert!(html.contains("data-insular-motion"), "{html}");
    assert!(
        meta.motion
            .features
            .contains(&crate::runtime::motion_assets::MotionFeature::Tween)
    );
    assert!(
        meta.motion
            .features
            .contains(&crate::runtime::motion_assets::MotionFeature::Spring)
    );
    assert!(
        meta.motion
            .features
            .contains(&crate::runtime::motion_assets::MotionFeature::Gesture)
    );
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

#[test]
fn metadata_from_nodes_and_html_report_islands_and_salt() {
    let nodes = vec![mrk::Node::Element(
        mrk::el("div")
            .append_attrs(vec![
                mrk::attr("data-insular-island").value("counter"),
                mrk::attr("data-insular-salt-click")
                    .value(r#"{"m":["prevent-default"],"a":["toggle",".menu","open"]}"#),
                mrk::attr("data-insular-bridge-link").value("{}"),
                mrk::attr("data-insular-bridge-stream").value("/events"),
                mrk::attr("data-insular-motion").value(r#"{"exit":{"opacity":0}}"#),
            ])
            .set_children(vec![mrk::Node::from("x")]),
    )];

    let meta = metadata_from_nodes(&nodes);
    assert!(meta.islands.contains("counter"));
    assert!(meta.salt.actions.contains("toggle"));
    assert!(meta.salt.modifiers.contains("prevent-default"));
    assert!(meta.salt.bridge_links);
    assert!(meta.salt.bridge_stream);
    assert!(
        meta.motion
            .features
            .contains(&crate::runtime::motion_assets::MotionFeature::Presence)
    );

    let html = crate::render_nodes(&nodes);
    let from_html = metadata_from_html(&html);
    assert!(from_html.islands.contains("counter"));
    assert!(from_html.salt.actions.contains("toggle"));
    assert!(from_html.salt.modifiers.contains("prevent-default"));
    assert!(from_html.salt.bridge_links);
    assert!(from_html.salt.bridge_stream);
    assert!(
        from_html
            .motion
            .features
            .contains(&crate::runtime::motion_assets::MotionFeature::Presence)
    );
}

#[test]
fn render_page_emits_stylesheet_rules_or_inline_styles_by_config() {
    let root = temp_root();
    write(
        root.join("pages/index.html"),
        r#"<link rel="insular-import" href="insular:motion"><motion initial="{{ { opacity: 0 } }}" animate="{{ { opacity: 1 } }}">Hi</motion>"#,
    );
    let engine = ViewEngine::load(&root).unwrap();
    let (html, meta) = engine
        .render_page_with_metadata("index", &BTreeMap::new(), None)
        .unwrap();
    assert!(
        html.contains(r#"data-insular-motion-style="9e40c58ddc60b42c""#),
        "{html}"
    );
    assert!(
        html.contains(
            r#"<style data-insular-motion-rules>[data-insular-motion-style="9e40c58ddc60b42c"]{opacity:0}</style>"#
        ),
        "{html}"
    );
    assert!(!html.contains(r#" style="opacity"#), "{html}");
    assert!(
        meta.motion
            .features
            .contains(&crate::runtime::motion_assets::MotionFeature::Tween)
    );

    let (nodes, _) = engine
        .render_page_nodes_with_metadata("index", &BTreeMap::new(), None)
        .unwrap();
    assert!(
        crate::render_nodes(&nodes).contains("<style data-insular-motion-rules>"),
        "{nodes:?}"
    );

    let inline_root = temp_root();
    write(
        inline_root.join("insular.json"),
        r#"{"motion":{"styles":"inline"}}"#,
    );
    write(
        inline_root.join("pages/index.html"),
        r#"<link rel="insular-import" href="insular:motion"><motion initial="{{ { opacity: 0 } }}" animate="{{ { opacity: 1 } }}">Hi</motion>"#,
    );
    let inline_engine = ViewEngine::load(&inline_root).unwrap();
    let (inline_html, _) = inline_engine
        .render_page_with_metadata("index", &BTreeMap::new(), None)
        .unwrap();
    assert!(
        inline_html.contains(r#"style="opacity:0""#),
        "{inline_html}"
    );
    assert!(
        !inline_html.contains("data-insular-motion-style"),
        "{inline_html}"
    );
    assert!(
        !inline_html.contains("data-insular-motion-rules"),
        "{inline_html}"
    );

    let component_root = temp_root();
    write(
        component_root.join("insular.json"),
        r#"{"motion":{"styles":"inline"}}"#,
    );
    write(
        component_root.join("components/badge.html"),
        r#"<link rel="insular-import" href="insular:motion"><motion initial="{{ { opacity: 0 } }}">Hi</motion>"#,
    );
    let component_engine = ViewEngine::load(&component_root).unwrap();
    let component_html = component_engine.render("badge", &BTreeMap::new()).unwrap();
    assert!(
        component_html.contains(r#"style="opacity:0""#),
        "{component_html}"
    );
    assert!(
        !component_html.contains("data-insular-motion-style"),
        "{component_html}"
    );
}
