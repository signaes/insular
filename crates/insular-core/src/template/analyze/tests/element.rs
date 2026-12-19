//! Tests for element analysis helpers and diagnostics.

use std::path::Path;

use super::super::Aliases;
use super::super::analyzer::Analyzer;
use super::super::import::ImportStack;

#[test]
fn empty_text_produces_no_node() {
    let mut stack = ImportStack::new();
    let aliases = Aliases::new();
    let mut analyzer = Analyzer::new("", Path::new("page.html"), &mut stack, &aliases);
    let node = mrk_html::Node::Text(mrk_html::Text {
        value: String::new(),
        span: mrk_html::Span::new(0, 0),
    });

    assert!(analyzer.analyze_node(&node).unwrap().is_none());
}

#[test]
fn import_element_with_children_is_a_diagnostic() {
    let mut stack = ImportStack::new();
    let aliases = Aliases::new();
    let source = r#"<link rel="insular-import" href="./x.html">child</link>"#;
    let mut analyzer = Analyzer::new(source, Path::new("page.html"), &mut stack, &aliases);
    let link = mrk_html::Element {
        name: "link".to_string(),
        local_name: "link".to_string(),
        attributes: vec![
            mrk_html::Attribute {
                name: "rel".to_string(),
                value: Some("insular-import".to_string()),
                span: mrk_html::Span::new(0, 0),
                name_span: mrk_html::Span::new(0, 0),
                value_span: Some(mrk_html::Span::new(0, 0)),
            },
            mrk_html::Attribute {
                name: "href".to_string(),
                value: Some("./x.html".to_string()),
                span: mrk_html::Span::new(0, 0),
                name_span: mrk_html::Span::new(0, 0),
                value_span: Some(mrk_html::Span::new(0, 0)),
            },
        ],
        children: vec![mrk_html::Node::Text(mrk_html::Text {
            value: "child".to_string(),
            span: mrk_html::Span::new(0, 0),
        })],
        span: mrk_html::Span::new(0, 0),
        name_span: mrk_html::Span::new(0, 0),
    };
    let nodes = vec![mrk_html::Node::Element(link)];

    analyzer.analyze_document(&nodes).unwrap();
    assert!(
        analyzer
            .diagnostics
            .iter()
            .any(|d| d.message.contains("void elements"))
    );
}
