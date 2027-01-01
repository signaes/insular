use super::*;

use std::path::PathBuf;

use insular_core::template::analyze::Aliases;

use super::body::find_identifier;

#[test]
fn parses_frontmatter_and_body() {
    let source = "---\ntitle: Hello\n---\n\n# Hello\n";
    let parsed = parse(source, Path::new("content/hello.md")).unwrap();

    assert_eq!(
        parsed.frontmatter.get("title"),
        Some(&Value::from("Hello".to_string()))
    );
    assert_eq!(parsed.body_markdown.trim(), "# Hello");
    assert!(parsed.body_html.contains("<h1>Hello</h1>"));
}

#[test]
fn no_frontmatter_parses_body_only() {
    let source = "# Hello\n";
    let parsed = parse(source, Path::new("content/hello.md")).unwrap();

    assert!(parsed.frontmatter.is_empty());
    assert_eq!(parsed.body_markdown.trim(), "# Hello");
}

#[test]
fn table_extension_renders_table() {
    let source = "| a | b |\n|---|---|\n| 1 | 2 |\n";
    let html = markdown_to_html(source);
    assert!(html.contains("<table>"));
}

#[test]
fn rewrite_urls_updates_links_and_images() {
    let source = "[text](old-link)\n\n![alt](old-img)\n";
    let rewritten = rewrite_urls(source, |url| format!("rewritten-{url}"));
    assert!(rewritten.contains("[text](rewritten-old-link)"));
    assert!(rewritten.contains("![alt](rewritten-old-img)"));
}

#[test]
fn malformed_frontmatter_is_an_error() {
    let source = "---\ntitle: [\n---\n\nbody\n";
    let err = parse(source, Path::new("content/bad.md")).unwrap_err();
    assert!(err.message.contains("invalid YAML frontmatter"));
}

#[test]
fn frontmatter_without_closing_delimiter_is_treated_as_body() {
    let source = "---\ntitle: Hello\nbody\n";
    let parsed = parse(source, Path::new("content/a.md")).unwrap();
    assert!(parsed.frontmatter.is_empty());
    assert!(parsed.body_markdown.starts_with("---"));
}

#[test]
fn frontmatter_ignores_inner_delimiter_like_text() {
    let source = "---\ntitle: a---b\n---\nBody\n";
    let parsed = parse(source, Path::new("content/a.md")).unwrap();
    assert_eq!(
        parsed.frontmatter.get("title"),
        Some(&Value::from("a---b".to_string()))
    );
    assert_eq!(parsed.body_markdown, "\nBody\n");
}

#[test]
fn frontmatter_without_trailing_newline_has_empty_body() {
    let source = "---\ntitle: x\n---";
    let parsed = parse(source, Path::new("content/a.md")).unwrap();
    assert_eq!(parsed.body_markdown, "");
    assert_eq!(parsed.body_html, "");
}

#[test]
fn frontmatter_must_be_a_mapping() {
    let source = "---\n- one\n- two\n---\nBody\n";
    let err = parse(source, Path::new("content/a.md")).unwrap_err();
    assert!(err.message.contains("must be an object"));
}

#[test]
fn frontmatter_converts_every_yaml_value_shape() {
    let source = "---\n1: skipped\nnull_v: null\nbool_v: true\nint_v: 42\nfloat_v: 1.5\n\
                  str_v: hi\nseq_v:\n  - 1\n  - two\nmap_v:\n  k: v\n  \
                  1: skipped\ntag_v: !custom tagged\n---\nBody\n";
    let parsed = parse(source, Path::new("content/a.md")).unwrap();
    let fm = &parsed.frontmatter;

    assert_eq!(fm.get("null_v"), Some(&Value::Null));
    assert_eq!(fm.get("bool_v"), Some(&Value::Bool(true)));
    assert_eq!(fm.get("int_v"), Some(&Value::Int(42)));
    assert_eq!(fm.get("float_v"), Some(&Value::Float(1.5)));
    assert_eq!(fm.get("str_v"), Some(&Value::from("hi")));
    assert_eq!(
        fm.get("seq_v"),
        Some(&Value::List(vec![Value::Int(1), Value::from("two"),]))
    );
    let mut map = BTreeMap::new();
    map.insert("k".to_string(), Value::from("v"));
    assert_eq!(fm.get("map_v"), Some(&Value::Map(map)));
    assert_eq!(fm.get("tag_v"), Some(&Value::from("tagged")));
}

#[test]
fn rewrite_urls_skips_reference_links_without_inline_url() {
    let source = "[text][ref]\n\n[ref]: https://example.com\n";
    let rewritten = rewrite_urls(source, |url| format!("rewritten-{url}"));
    assert_eq!(rewritten, source);
}

#[test]
fn rewrite_urls_skips_non_link_events() {
    let source = "# Heading\n\nParagraph with `code`.\n";
    let rewritten = rewrite_urls(source, |url| format!("rewritten-{url}"));
    assert_eq!(rewritten, source);
}

fn element(name: &str, children: Vec<Node>) -> Node {
    let mut el = Element::new(name.to_string());
    el.children = children;
    Node::Element(el)
}

fn text(value: &str) -> Node {
    Node::Text(std::borrow::Cow::Owned(value.to_string()))
}

fn attr(name: &str, value: Option<&str>) -> Attribute {
    match value {
        Some(value) => {
            Attribute::new(std::borrow::Cow::Owned(name.to_string())).value(value.to_string())
        }
        None => Attribute::new(std::borrow::Cow::Owned(name.to_string())),
    }
}

#[test]
fn to_markdown_renders_headings_and_paragraphs() {
    let nodes = vec![
        element("h1", vec![text("One")]),
        element("h2", vec![text("Two")]),
        element("h3", vec![text("Three")]),
        element("h4", vec![text("Four")]),
        element("h5", vec![text("Five")]),
        element("h6", vec![text("Six")]),
        element("p", vec![text("Para")]),
        element("p", vec![text("Second")]),
    ];
    assert_eq!(
        mrk_nodes_to_markdown(&nodes),
        "# One\n## Two\n### Three\n#### Four\n##### Five\n###### Six\nPara\nSecond\n"
    );
}

#[test]
fn to_markdown_renders_links_images_and_inline_formatting() {
    let mut link = Element::new("a");
    link.attributes = vec![attr("href", Some("/x")), attr("class", None)];
    link.children = vec![text("Go"), Node::Raw(std::borrow::Cow::Borrowed("!"))];

    let mut img = Element::new("img");
    img.attributes = vec![attr("src", Some("/a.png")), attr("alt", Some("Alt"))];

    let mut bool_attr_first = Element::new("a");
    bool_attr_first.attributes = vec![attr("href", None), attr("href", Some("/y"))];
    bool_attr_first.children = vec![text("Y")];

    let nodes = vec![
        Node::Element(link),
        element("strong", vec![text("bold")]),
        element("b", vec![text("b")]),
        element("em", vec![text("em")]),
        element("i", vec![text("i")]),
        element("code", vec![text("code")]),
        element("br", vec![]),
        Node::Element(img),
        Node::Element(bool_attr_first),
        element("div", vec![text("div")]),
        element("span", vec![text("span")]),
        element("section", vec![text("section")]),
        element("article", vec![text("article")]),
        element("main", vec![text("main")]),
        element("header", vec![text("header")]),
        element("footer", vec![text("footer")]),
        element("nav", vec![text("nav")]),
        element("aside", vec![text("aside")]),
        element("custom", vec![text("custom")]),
        Node::Raw(std::borrow::Cow::Borrowed("<hr>")),
    ];
    let out = mrk_nodes_to_markdown(&nodes);
    assert_eq!(
        out,
        "[Go!](/x)**bold****b***em**i*`code`\n![Alt](/a.png)[Y](/y)divspansectionarticlemainheaderfooternavasidecustom<hr>"
    );
}

#[test]
fn to_markdown_renders_lists_and_nested_lists() {
    let ul = element(
        "ul",
        vec![
            element("li", vec![text("one")]),
            text("stray"),
            element(
                "li",
                vec![
                    text("two"),
                    element("ul", vec![element("li", vec![text("nested")])]),
                ],
            ),
        ],
    );
    let ol = element(
        "ol",
        vec![
            element("li", vec![text("first")]),
            element("li", vec![text("second")]),
        ],
    );
    let stray_li = element("li", vec![text("lone")]);

    let out = mrk_nodes_to_markdown(&[ul, ol, stray_li]);
    assert_eq!(
        out,
        "- one\nstray- two\n  - nested\n\n1. first\n2. second\n- lone\n"
    );
}

#[test]
fn to_markdown_renders_code_blocks_and_blockquotes() {
    let with_code = element(
        "pre",
        vec![text("ignored"), element("code", vec![text("let x = 1;")])],
    );
    let without_code = element("pre", vec![text("plain")]);
    let quote = element(
        "blockquote",
        vec![element("p", vec![text("line one")]), text("line two")],
    );

    let out = mrk_nodes_to_markdown(&[text("lead"), with_code, without_code, text("tail"), quote]);
    assert_eq!(
        out,
        "lead\n```\nlet x = 1;\n```\n```\nplain\n```\ntail\n> line one\n> line two\n"
    );
}

#[test]
fn to_markdown_escapes_special_text_characters() {
    let nodes = vec![text("a[b]c*d`e_f")];
    assert_eq!(mrk_nodes_to_markdown(&nodes), r"a\[b\]c\*d\`e\_f");
}

fn markdown_temp_dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("insular-markdown-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("content")).unwrap();
    dir
}

fn write_markdown_file(dir: &Path, relative: &str, content: &str) {
    let path = dir.join(relative);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, content).unwrap();
}

#[test]
fn parsed_markdown_records_body_line_and_column_offsets() {
    let parsed = parse("---\ntitle: Hi\n---\n\nBody\n", Path::new("content/a.md")).unwrap();
    assert_eq!(parsed.body_line_offset, 2);
    assert_eq!(parsed.body_column_offset, 3);

    let plain = parse("Body\n", Path::new("content/b.md")).unwrap();
    assert_eq!(plain.body_line_offset, 0);
    assert_eq!(plain.body_column_offset, 0);

    let unclosed = parse("---\ntitle: Hi\nbody\n", Path::new("content/c.md")).unwrap();
    assert_eq!(unclosed.body_line_offset, 0);
    assert_eq!(unclosed.body_column_offset, 0);
}

#[test]
fn source_map_maps_raw_html_and_generated_html_positions() {
    let markdown = "# Title\n\n<card title=\"Hi\">\nbody\n</card>\n\nText with *em* here.\n";
    let (html, map) = markdown_to_html_with_map(markdown);

    let card = html.find("<card").unwrap();
    assert_eq!(map.map_position(&html, markdown, card), (3, 1));

    let title = html.find("title=").unwrap();
    assert_eq!(map.map_position(&html, markdown, title), (3, 7));

    let em = html.find("<em>").unwrap();
    assert_eq!(map.map_position(&html, markdown, em).0, 7);

    let text = html.find("Text").unwrap();
    assert_eq!(map.map_position(&html, markdown, text), (7, 1));

    let (_, empty_map) = markdown_to_html_with_map("");
    assert_eq!(empty_map.map_position("", "", 0), (1, 1));
}

#[test]
fn source_map_handles_escaped_text_and_missing_newlines() {
    let markdown = "a < b & c\n\nnext\n";
    let (html, map) = markdown_to_html_with_map(markdown);
    assert!(html.contains("a &lt; b &amp; c"));

    let escaped = html.find("&lt;").unwrap();
    assert_eq!(map.map_position(&html, markdown, escaped).0, 1);

    let end = html.len();
    assert_eq!(map.map_position(&html, markdown, end).0, 4);
}

#[test]
fn line_column_helpers_round_trip_and_clamp() {
    assert_eq!(line_column_at("a\nbc\n", 0), (1, 1));
    assert_eq!(line_column_at("a\nbc\n", 3), (2, 2));
    assert_eq!(line_column_at("a\nbc\n", 999), (3, 1));
    assert_eq!(line_column_at("é\nx", 3), (2, 1));

    assert_eq!(line_column_to_offset("a\nbc\n", 2, 2), 3);
    assert_eq!(line_column_to_offset("a\nbc\n", 9, 1), 5);
    assert_eq!(line_column_to_offset("a\nbc\n", 1, 99), 1);
    assert_eq!(line_column_to_offset("é\nx", 2, 1), 3);
}

#[test]
fn analyze_resolves_components_in_a_markdown_document() {
    let dir = markdown_temp_dir("analyze");
    write_markdown_file(
        &dir,
        "components/card.html",
        "<article><h2>{{ title }}</h2><slot></slot></article>",
    );
    let path = dir.join("content/post.md");
    let aliases = Aliases::new().with_components_root(dir.join("components"));
    let source = "---\ntitle: Hi\n---\n\n# Hi\n\n\
        <link rel=\"insular-import\" href=\"{{ components('card.html') }}\">\n\n\
        <card title=\"Hi\"><p>Child</p></card>\n";

    let template = analyze(source, &path, &aliases).unwrap();
    assert!(
        template
            .analyzed()
            .imports
            .values()
            .any(|def| def.tag == "card")
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn analyze_resolves_content_imports_in_a_markdown_document() {
    let dir = markdown_temp_dir("analyze-content");
    write_markdown_file(
        &dir,
        "content/note.md",
        "---\ntitle: Note\n---\n\n# {{ title }}\n",
    );
    let path = dir.join("content/post.md");
    let aliases = Aliases::new()
        .with_content_root(dir.join("content"))
        .with_precompiled(
            dir.join("content/note.md"),
            "<article><h2>{{ title }}</h2></article>",
        );
    let source = "# Hi\n\n\
        <link rel=\"insular-import\" href=\"{{ content('note.md') }}\" as=\"note-card\">\n\n\
        <note-card title=\"From markdown\"></note-card>\n";

    let template = analyze(source, &path, &aliases).unwrap();
    assert!(template.analyzed().imports.contains_key("note-card"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn analyze_reports_frontmatter_and_body_errors_at_markdown_lines() {
    let dir = markdown_temp_dir("analyze-errors");
    let path = dir.join("content/post.md");
    let aliases = Aliases::new();

    let err = analyze("---\ntitle: [\n---\n\nbody\n", &path, &aliases).unwrap_err();
    assert!(
        err.diagnostics[0]
            .message
            .contains("invalid YAML frontmatter"),
        "{}",
        err.diagnostics[0].message
    );
    assert_eq!(err.diagnostics[0].path, path);

    let err = analyze("# Hi\n\n<div :foo></div>\n", &path, &aliases).unwrap_err();
    let diagnostic = &err.diagnostics[0];
    assert!(
        diagnostic.message.contains("unknown directive"),
        "{}",
        diagnostic.message
    );
    assert_eq!(diagnostic.line, 3);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn parse_body_analyzes_markdown_html_as_a_page_fragment() {
    let body = parse_body(
        "Hello {{ name }}\n\n<template slot=\"aside\">\n<p>Side</p>\n</template>\n",
        0,
        0,
        Path::new("content/post.md"),
        Path::new("content/post.md"),
        &Aliases::new(),
    )
    .unwrap();

    assert_eq!(body.template().props(), ["name".to_string()]);
    assert_eq!(body.named_slot_names(), vec!["aside".to_string()]);

    let nodes = body.named_slot_nodes_with_context(
        "aside",
        &insular_core::Props::new(),
        &insular_core::template::render::Context::default(),
    );
    assert!(!nodes.is_empty());
}

#[test]
fn parse_body_reports_malformed_html_at_markdown_line() {
    let err = parse_body(
        "<!DOCTYPE html>\n",
        2,
        3,
        Path::new("content/post.md"),
        Path::new("content/post.md"),
        &Aliases::new(),
    )
    .unwrap_err();

    let diagnostic = &err.diagnostics[0];
    assert_eq!(diagnostic.path, PathBuf::from("content/post.md"));
    assert_eq!(diagnostic.line, 3);
    assert!(diagnostic.message.contains("markdown HTML error"));
}

#[test]
fn parse_body_explains_mismatched_component_tags() {
    let err = parse_body(
        "Intro <card title=\"x\">\n  <p>Body</p>\n</card>\n",
        0,
        0,
        Path::new("content/post.md"),
        Path::new("content/post.md"),
        &Aliases::new(),
    )
    .unwrap_err();

    let message = &err.diagnostics[0].message;
    assert!(message.contains("mismatched end tag"), "{message}");
    assert!(
        message.contains("raw HTML component tags must be balanced"),
        "{message}"
    );
}

#[test]
fn parse_body_reports_unknown_component_and_invalid_prop_at_markdown_line() {
    let dir = markdown_temp_dir("diagnostics");
    write_markdown_file(
        &dir,
        "components/card.html",
        "<article><slot></slot></article>",
    );
    let origin = dir.join("content/post.md");

    let missing = parse_body(
        "Intro\n\n<link rel=\"insular-import\" href=\"../components/missing.html\">\n",
        0,
        0,
        &origin,
        Path::new("content/post.md"),
        &Aliases::new(),
    )
    .unwrap_err();
    assert_eq!(missing.diagnostics[0].line, 3);
    assert!(
        missing.diagnostics[0].message.contains("unknown component"),
        "{:?}",
        missing.diagnostics
    );

    let duplicate = parse_body(
        "Intro\n\n<link rel=\"insular-import\" href=\"../components/card.html\">\n\n\
         <card title=\"a\" title=\"b\">\n</card>\n",
        0,
        0,
        &origin,
        Path::new("content/post.md"),
        &Aliases::new(),
    )
    .unwrap_err();
    assert_eq!(duplicate.diagnostics[0].line, 5);
    assert!(
        duplicate.diagnostics[0]
            .message
            .contains("set more than once"),
        "{:?}",
        duplicate.diagnostics
    );

    let bad_directive = parse_body(
        "Intro\n\n<link rel=\"insular-import\" href=\"../components/card.html\">\n\n\
         <card :if=\"!\">\n</card>\n",
        0,
        0,
        &origin,
        Path::new("content/post.md"),
        &Aliases::new(),
    )
    .unwrap_err();
    assert_eq!(bad_directive.diagnostics[0].line, 5);
    assert!(bad_directive.diagnostics[0].message.contains("unexpected"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn parse_body_keeps_component_file_diagnostics_unmapped() {
    let dir = markdown_temp_dir("component-error");
    write_markdown_file(
        &dir,
        "components/card.html",
        "<article :if=\"!\"></article>",
    );
    let origin = dir.join("content/post.md");

    let err = parse_body(
        "<link rel=\"insular-import\" href=\"../components/card.html\">\n\n<card></card>\n",
        0,
        0,
        &origin,
        Path::new("content/post.md"),
        &Aliases::new(),
    )
    .unwrap_err();

    assert_eq!(
        err.diagnostics[0].path,
        dir.join("content/../components/card.html")
    );
    assert_eq!(err.diagnostics[0].line, 1);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn relocate_prop_diagnostic_finds_identifier_and_falls_back() {
    let body = parse_body(
        "missingly {{ missing }}\n",
        2,
        3,
        Path::new("content/post.md"),
        Path::new("content/post.md"),
        &Aliases::new(),
    )
    .unwrap();

    let moved = body.relocate_prop_diagnostic(Diagnostic::new(
        "content/post.md",
        1,
        1,
        "missing prop `missing`",
    ));
    assert_eq!((moved.line, moved.column), (3, 17));

    let absent = body.relocate_prop_diagnostic(Diagnostic::new(
        "content/post.md",
        1,
        1,
        "missing prop `absent`",
    ));
    assert_eq!((absent.line, absent.column), (1, 1));

    let other =
        body.relocate_prop_diagnostic(Diagnostic::new("content/post.md", 4, 5, "some other error"));
    assert_eq!((other.line, other.column), (4, 5));
}

#[test]
fn find_identifier_rejects_partial_matches() {
    assert_eq!(find_identifier("foo bar", "bar"), Some(4));
    assert_eq!(find_identifier("foobar bar", "bar"), Some(7));
    assert_eq!(find_identifier("foobar", "bar"), None);
}

#[test]
fn source_map_maps_mismatched_segments_and_clamps_boundaries() {
    let map = MarkdownSourceMap::from_segments(vec![SourceSegment {
        out_start: 0,
        out_end: 3,
        md_start: 0,
        md_end: 8,
    }]);
    assert_eq!(map.map_position("x\ny", "aa\nbb\ncc", 0), (1, 1));
    assert_eq!(map.map_position("x\ny", "aa\nbb\ncc", 1), (1, 2));
    assert_eq!(map.map_position("x\ny", "aa\nbb\ncc", 2), (2, 1));

    let short = MarkdownSourceMap::from_segments(vec![SourceSegment {
        out_start: 0,
        out_end: 5,
        md_start: 0,
        md_end: 1,
    }]);
    assert_eq!(short.map_position("a\nb\nc", "x", 4), (1, 2));
    assert_eq!(line_column_at("é", 1), (1, 1));
}

#[test]
fn relocate_prop_diagnostic_prefers_interpolation_over_prose() {
    let body = parse_body(
        "The author of this post is on line one.\n\n{{ author }}\n",
        0,
        0,
        Path::new("content/post.md"),
        Path::new("content/post.md"),
        &Aliases::new(),
    )
    .unwrap();

    let moved = body.relocate_prop_diagnostic(Diagnostic::new(
        "content/post.md",
        1,
        1,
        "missing prop `author`",
    ));
    assert_eq!((moved.line, moved.column), (3, 4));

    let unclosed = parse_body(
        "{{ author\n",
        0,
        0,
        Path::new("content/post.md"),
        Path::new("content/post.md"),
        &Aliases::new(),
    )
    .unwrap();
    let fallback = unclosed.relocate_prop_diagnostic(Diagnostic::new(
        "content/post.md",
        1,
        1,
        "missing prop `author`",
    ));
    assert_eq!((fallback.line, fallback.column), (1, 4));
}
