//! Tests for element analysis helpers and diagnostics.

use std::path::Path;

use super::super::Aliases;
use super::super::analyze;
use super::super::analyzer::Analyzer;
use super::super::import::ImportStack;
use super::make_temp;
use super::write_file;

#[test]
fn empty_text_produces_no_node() {
    let mut stack = ImportStack::new();
    let aliases = Aliases::new();
    let mut analyzer = Analyzer::new("", Path::new("page.html"), &mut stack, &aliases);
    let node = mrk_parse_html::Node::Text(mrk_parse_html::Text {
        value: String::new(),
        span: mrk_parse_html::Span::new(0, 0),
    });

    assert!(analyzer.analyze_node(&node).unwrap().is_none());
}

#[test]
fn code_and_pre_content_stays_literal() {
    let template = analyze(
        "<p>Before {{ name }}</p><pre><code class=\"lang\">{{ item.name }}\n&lt;span&gt;</code></pre><p><code>{{ inline }}</code></p>",
        Path::new("page.html"),
    )
    .unwrap();

    assert_eq!(template.props, vec!["name".to_string()]);

    let props = crate::Props::from([("name".to_string(), crate::Value::from("Ada"))]);
    let html = crate::template::render::render(
        &template,
        &props,
        &crate::template::ast::AnalyzedSlots::default(),
    );
    assert!(html.contains("<p>Before Ada</p>"), "{html}");
    assert!(
        html.contains("<pre><code class=\"lang\">{{ item.name }}\n&lt;span&gt;</code></pre>"),
        "{html}"
    );
    assert!(html.contains("<p><code>{{ inline }}</code></p>"), "{html}");
}

#[test]
fn components_and_directives_inside_code_stay_literal() {
    let dir = make_temp();
    write_file(&dir, "card.html", "<article>{{ title }}</article>");
    write_file(
        &dir,
        "page.html",
        r#"<link rel="insular-import" href="./card.html"><pre><!doctype x><!-- note --><code disabled><card title="x" :if="false">{{ title }}</card></code></pre>"#,
    );

    let template = analyze(
        &std::fs::read_to_string(dir.join("page.html")).unwrap(),
        &dir.join("page.html"),
    )
    .unwrap();

    assert!(template.props.is_empty());
    let html = crate::template::render::render(
        &template,
        &crate::Props::new(),
        &crate::template::ast::AnalyzedSlots::default(),
    );
    assert!(
        html.contains(
            "<pre><!doctype x><!-- note --><code disabled><card title=\"x\" :if=\"false\">{{ title }}</card></code></pre>"
        ),
        "{html}"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn import_element_with_children_is_a_diagnostic() {
    let mut stack = ImportStack::new();
    let aliases = Aliases::new();
    let source = r#"<link rel="insular-import" href="./x.html">child</link>"#;
    let mut analyzer = Analyzer::new(source, Path::new("page.html"), &mut stack, &aliases);
    let link = mrk_parse_html::Element {
        name: "link".to_string(),
        local_name: "link".to_string(),
        attributes: vec![
            mrk_parse_html::Attribute {
                name: "rel".to_string(),
                value: mrk_parse_html::AttributeValue::Value {
                    text: "insular-import".to_string(),
                    span: mrk_parse_html::Span::new(0, 0),
                },
                span: mrk_parse_html::Span::new(0, 0),
                name_span: mrk_parse_html::Span::new(0, 0),
            },
            mrk_parse_html::Attribute {
                name: "href".to_string(),
                value: mrk_parse_html::AttributeValue::Value {
                    text: "./x.html".to_string(),
                    span: mrk_parse_html::Span::new(0, 0),
                },
                span: mrk_parse_html::Span::new(0, 0),
                name_span: mrk_parse_html::Span::new(0, 0),
            },
        ],
        children: vec![mrk_parse_html::Node::Text(mrk_parse_html::Text {
            value: "child".to_string(),
            span: mrk_parse_html::Span::new(0, 0),
        })],
        span: mrk_parse_html::Span::new(0, 0),
        name_span: mrk_parse_html::Span::new(0, 0),
    };
    let nodes = vec![mrk_parse_html::Node::Element(link)];

    analyzer.analyze_document(&nodes).unwrap();
    assert!(
        analyzer
            .diagnostics
            .iter()
            .any(|d| d.message.contains("void elements"))
    );
}
