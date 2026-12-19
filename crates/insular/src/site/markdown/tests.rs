use super::*;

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
