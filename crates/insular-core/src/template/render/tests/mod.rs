//! Tests for the template renderer, grouped by responsibility.

#![allow(clippy::unwrap_used, clippy::expect_used)] // Tests fail fast by panicking; production paths deny both lints.

mod branch;
mod component;
mod element;
mod motion;
mod salt;
mod slots;

use std::collections::BTreeMap;
use std::io::Write;

use crate::Value;
use crate::template::ast::AnalyzedSlots;
use crate::value;

use super::render;

pub(super) fn render_string(source: &str) -> String {
    let template =
        crate::template::analyze::analyze(source, std::path::Path::new("page.html")).unwrap();
    render(&template, &BTreeMap::new(), &AnalyzedSlots::default())
}

pub(super) fn render_with_props(source: &str, props: BTreeMap<String, Value>) -> String {
    let template =
        crate::template::analyze::analyze(source, std::path::Path::new("page.html")).unwrap();
    render(&template, &props, &AnalyzedSlots::default())
}

pub(super) fn make_temp() -> std::path::PathBuf {
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let count = COUNTER.fetch_add(1, Ordering::SeqCst);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();

    let dir = std::env::temp_dir().join(format!("insular-render-test-{nanos}-{count}"));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

pub(super) fn write_file(dir: &std::path::Path, name: &str, content: &str) {
    let path = dir.join(name);
    let mut file = std::fs::File::create(&path).unwrap();
    file.write_all(content.as_bytes()).unwrap();
}

#[test]
fn renders_static_html_unchanged() {
    assert_eq!(render_string("<p>hi</p>"), "<p>hi</p>");
}

#[test]
fn escapes_text_interpolation() {
    let mut props = BTreeMap::new();
    props.insert("x".to_string(), Value::from("a < b & c"));
    assert_eq!(
        render_with_props("<p>{{ x }}</p>", props),
        "<p>a &lt; b &amp; c</p>"
    );
}

#[test]
fn escapes_attribute_interpolation() {
    let mut props = BTreeMap::new();
    props.insert("x".to_string(), Value::from("\"quoted\""));
    assert_eq!(
        render_with_props("<p class=\"{{ x }}\"></p>", props),
        "<p class=\"&quot;quoted&quot;\"></p>"
    );
}

#[test]
fn unknown_tag_renders_literally() {
    let template =
        crate::template::analyze::analyze("<card></card>", std::path::Path::new("page.html"))
            .unwrap();
    let output = render(&template, &BTreeMap::new(), &AnalyzedSlots::default());
    assert_eq!(output, "<card></card>");
}

#[test]
fn if_else_chain_renders_correct_branch() {
    let template = crate::template::analyze::analyze(
        "<div><p :if=\"ok\">yes</p><p :else-if=\"maybe\">maybe</p><p :else>no</p></div>",
        std::path::Path::new("page.html"),
    )
    .unwrap();
    let props = value!({ "ok" => false, "maybe" => true });
    let props = if let Value::Map(map) = props {
        map
    } else {
        BTreeMap::new()
    };
    let output = render(&template, &props, &AnalyzedSlots::default());
    assert_eq!(output, "<div><p>maybe</p></div>");
}

#[test]
fn render_nodes_matches_render_string() {
    let template =
        crate::template::analyze::analyze("<p>{{ x }}</p>", std::path::Path::new("page.html"))
            .unwrap();
    let props = BTreeMap::from([("x".to_string(), Value::from("hi"))]);
    let slots = AnalyzedSlots::default();
    let nodes = super::render_nodes(&template.roots, &props, &slots);
    let rendered: String = nodes.iter().map(mrk::Renderable::render).collect();
    assert_eq!(rendered, render(&template, &props, &slots));
    assert_eq!(rendered, "<p>hi</p>");
}

#[test]
fn text_interpolation_edge_cases_render_statically() {
    assert_eq!(render_string("{{ a{b}c }}"), "{{ a{b}c }}");
    assert_eq!(render_string("{{ x"), "{{ x}");
    assert_eq!(render_string("{{ ! }}"), "{{ ! }}");
    assert_eq!(
        render_string("{ not interpolation }"),
        "{ not interpolation }"
    );
}

#[test]
fn svg_preserves_camel_case_element_names() {
    let template = crate::template::analyze::analyze(
        r#"<svg viewBox="0 0 10 10"><clipPath id="clip"><rect x="0" y="0" width="10" height="10"/></clipPath></svg>"#,
        std::path::Path::new("page.html"),
    )
    .unwrap();

    let output = render(&template, &BTreeMap::new(), &AnalyzedSlots::default());
    assert_eq!(
        output,
        r#"<svg viewBox="0 0 10 10"><clipPath id="clip"><rect x="0" y="0" width="10" height="10"></rect></clipPath></svg>"#
    );
}

#[test]
fn svg_void_elements_render_closing_tags() {
    let template = crate::template::analyze::analyze(
        r#"<svg viewBox="0 0 100 100"><circle cx="50" cy="50" r="40"><line x1="0" y1="0" x2="100" y2="100"></svg>"#,
        std::path::Path::new("page.html"),
    )
    .unwrap();

    let output = render(&template, &BTreeMap::new(), &AnalyzedSlots::default());
    assert_eq!(
        output,
        r#"<svg viewBox="0 0 100 100"><circle cx="50" cy="50" r="40"></circle><line x1="0" y1="0" x2="100" y2="100"></line></svg>"#
    );
}

#[test]
fn interpolation_ignores_braces_inside_string_literals() {
    let props = BTreeMap::from([
        ("ok".to_string(), Value::Bool(true)),
        ("kind".to_string(), Value::from("a}}b")),
    ]);
    let cases = [
        ("<p>{{ 'a}}b' }}</p>", "<p>a}}b</p>"),
        ("<p>{{ \"{{x}}\" }}</p>", "<p>{{x}}</p>"),
        ("<p>{{ 'it\\'s }}' }}</p>", "<p>it's }}</p>"),
        ("<p title=\"{{ 'a}}b' }}\"></p>", "<p title=\"a}}b\"></p>"),
        ("<p>{{ ok ? 'x}}y' : '{{z' }}</p>", "<p>x}}y</p>"),
        (
            "<p data-v=\"{{ ['a}}b', '{{c'] }}\"></p>",
            "<p data-v=\"[&quot;a}}b&quot;,&quot;{{c&quot;]\"></p>",
        ),
        (
            "<p data-v=\"{{ { 'k{{': kind } }}\"></p>",
            "<p data-v=\"{&quot;k{{&quot;:&quot;a}}b&quot;}\"></p>",
        ),
    ];

    for (source, expected) in cases {
        assert_eq!(
            render_with_props(source, props.clone()),
            expected,
            "{source}"
        );
    }
}
