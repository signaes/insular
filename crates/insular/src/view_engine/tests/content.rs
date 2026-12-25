use std::collections::BTreeMap;
use std::fs;

use crate::view_engine::{ViewEngine, ViewEngineError};

use super::{temp_root, write};

#[test]
fn render_content_renders_markdown_through_layout() {
    let root = temp_root();
    write(root.join("layouts/base.html"), "<main><slot></slot></main>");
    write(
        root.join("content/about.md"),
        "---\ntitle: About\n---\n\n# About\n\nHello.\n",
    );
    write(root.join("insular.json"), r#"{"layout":"base"}"#);

    let engine = ViewEngine::load(&root).unwrap();
    let html = engine
        .render_content("about", &BTreeMap::new(), None)
        .unwrap();

    assert_eq!(html, "<main><h1>About</h1>\n<p>Hello.</p>\n</main>");
}

#[test]
fn render_content_injects_page_props() {
    let root = temp_root();
    write(
        root.join("layouts/base.html"),
        "<h1>{{ title }}</h1><div :html=\"page.content\"></div><pre :html=\"page.markdown\"></pre>",
    );
    write(
        root.join("content/hello.md"),
        "---\ntitle: Hello\n---\n\nBody.\n",
    );
    write(root.join("insular.json"), r#"{"layout":"base"}"#);

    let engine = ViewEngine::load(&root).unwrap();
    let html = engine
        .render_content("hello", &BTreeMap::new(), None)
        .unwrap();

    assert!(html.contains("<h1>Hello</h1>"));
    assert!(html.contains("<div><p>Body.</p>\n</div>"));
    assert!(html.contains("<pre>"));
    assert!(html.contains("Body."));
    assert!(html.contains("</pre>"));
}

#[test]
fn render_content_uses_sidecar_props() {
    let root = temp_root();
    write(
        root.join("layouts/base.html"),
        "<span>{{ author }}</span><main><slot></slot></main>",
    );
    write(root.join("content/post.md"), "# Post\n");
    write(root.join("content/post.json"), r#"{"author":"Ada"}"#);
    write(root.join("insular.json"), r#"{"layout":"base"}"#);

    let engine = ViewEngine::load(&root).unwrap();
    let html = engine
        .render_content("post", &BTreeMap::new(), None)
        .unwrap();

    assert!(html.contains("<span>Ada</span>"));
    assert!(html.contains("<main><h1>Post</h1>\n</main>"));
}

#[test]
fn render_content_layout_override() {
    let root = temp_root();
    write(root.join("layouts/base.html"), "<main><slot></slot></main>");
    write(
        root.join("layouts/other.html"),
        "<article><slot></slot></article>",
    );
    write(root.join("content/about.md"), "# About\n");
    write(root.join("insular.json"), r#"{"layout":"base"}"#);

    let engine = ViewEngine::load(&root).unwrap();
    let html = engine
        .render_content("about", &BTreeMap::new(), Some(Some("other")))
        .unwrap();

    assert_eq!(html, "<article><h1>About</h1>\n</article>");
}

#[test]
fn render_content_layout_opt_out() {
    let root = temp_root();
    write(root.join("layouts/base.html"), "<main><slot></slot></main>");
    write(root.join("content/about.md"), "# About\n");
    write(root.join("insular.json"), r#"{"layout":"base"}"#);

    let engine = ViewEngine::load(&root).unwrap();
    let html = engine
        .render_content("about", &BTreeMap::new(), Some(None))
        .unwrap();

    assert_eq!(html, "<h1>About</h1>\n");
}

#[test]
fn render_content_errors_on_missing_content() {
    let root = temp_root();
    fs::create_dir_all(root.join("content")).unwrap();

    let engine = ViewEngine::load(&root).unwrap();
    let err = engine
        .render_content("missing", &BTreeMap::new(), None)
        .unwrap_err();

    assert_eq!(
        err,
        ViewEngineError::NotFound {
            kind: "content",
            name: "missing".to_string(),
        }
    );
}

#[test]
fn render_content_layout_from_frontmatter() {
    let root = temp_root();
    write(root.join("layouts/base.html"), "<main><slot></slot></main>");
    write(
        root.join("layouts/other.html"),
        "<article><slot></slot></article>",
    );
    write(
        root.join("content/about.md"),
        "---\nlayout: other\n---\n\n# About\n",
    );
    write(root.join("insular.json"), r#"{"layout":"base"}"#);

    let engine = ViewEngine::load(&root).unwrap();
    let html = engine
        .render_content("about", &BTreeMap::new(), None)
        .unwrap();

    assert_eq!(html, "<article><h1>About</h1>\n</article>");
}

#[test]
fn render_content_keeps_code_samples_literal() {
    let root = temp_root();
    write(
        root.join("content/code.md"),
        "Inline `{{ item.name }}` sample.\n\n\
         ```go\n{{ if .Enabled }}yes{{ end }}\n```\n\n    {{ item.name }}\n",
    );

    let engine = ViewEngine::load(&root).unwrap();
    let html = engine
        .render_content("code", &BTreeMap::new(), None)
        .unwrap();

    assert!(html.contains("<code>{{ item.name }}</code>"), "{html}");
    assert!(
        html.contains("<code class=\"language-go\">{{ if .Enabled }}yes{{ end }}"),
        "{html}"
    );
    assert!(html.contains("<pre><code>{{ item.name }}"), "{html}");
}

#[test]
fn render_content_expands_markdown_components_with_metadata_and_slots() {
    let root = temp_root();
    write(
        root.join("layouts/base.html"),
        "<main><slot></slot></main><aside><slot name=\"aside\"></slot></aside><div class=\"content\" :html=\"page.content\"></div>",
    );
    write(
        root.join("components/card.html"),
        "<article class=\"card\"><h2>{{ title }}</h2><slot></slot></article>",
    );
    write(
        root.join("components/counter.html"),
        "<button @click=\"toggle('.x', 'open')\"><slot></slot>{{ count }}</button>",
    );
    write(
        root.join("content/post.md"),
        "---\ntitle: Hello\nlayout: base\n---\n\n\
         <link rel=\"insular-import\" href=\"../components/card.html\">\n\
         <link rel=\"insular-import\" href=\"../components/counter.html\">\n\n\
         <card title=\"{{ title }}\">\n\
           <p>Child</p>\n\
         </card>\n\n\
         <counter :island=\"counter\" count=\"2\">\n\
         </counter>\n\n\
         <template slot=\"aside\">\n\
         <card title=\"Side\">\n\
           <p>Aside</p>\n\
         </card>\n\
         </template>\n",
    );

    let engine = ViewEngine::load(&root).unwrap();
    let (html, meta) = engine
        .render_content_with_metadata("post", &BTreeMap::new(), None)
        .unwrap();

    assert!(html.contains("<h2>Hello</h2>"), "{html}");
    assert!(html.contains("<p>Child</p>"), "{html}");
    assert!(html.contains("<h2>Side</h2>"), "{html}");
    assert!(html.contains("<p>Aside</p>"), "{html}");
    assert!(html.contains("data-insular-island=\"counter\""), "{html}");
    assert!(html.contains("data-insular-salt-click"), "{html}");
    assert!(html.contains("class=\"content\""), "{html}");
    assert!(!html.contains("<card"), "{html}");

    assert!(meta.islands.contains("counter"), "{meta:?}");
    assert!(meta.salt.actions.contains("toggle"), "{meta:?}");
}

#[test]
fn render_content_reports_component_diagnostics_with_content_path_and_line() {
    let root = temp_root();
    write(
        root.join("components/card.html"),
        "<article><slot></slot></article>",
    );
    write(
        root.join("content/missing.md"),
        "Intro\n\n<link rel=\"insular-import\" href=\"../components/nope.html\">\n",
    );
    let engine = ViewEngine::load(&root).unwrap();
    let err = engine
        .render_content("missing", &BTreeMap::new(), Some(None))
        .unwrap_err();
    let text = err.to_string();
    assert!(text.contains("content/missing.md:3:"), "{text}");
    assert!(text.contains("unknown component"), "{text}");

    write(
        root.join("content/duplicate.md"),
        "Intro\n\n<link rel=\"insular-import\" href=\"../components/card.html\">\n\n\
         <card title=\"a\" title=\"b\">\n</card>\n",
    );
    let engine = ViewEngine::load(&root).unwrap();
    let err = engine
        .render_content("duplicate", &BTreeMap::new(), Some(None))
        .unwrap_err();
    let text = err.to_string();
    assert!(text.contains("content/duplicate.md:5:"), "{text}");
    assert!(text.contains("set more than once"), "{text}");

    write(root.join("content/malformed.md"), "<div>\n</span>\n");
    let engine = ViewEngine::load(&root).unwrap();
    let err = engine
        .render_content("malformed", &BTreeMap::new(), Some(None))
        .unwrap_err();
    let text = err.to_string();
    assert!(text.contains("content/malformed.md:2:"), "{text}");
    assert!(text.contains("markdown HTML error"), "{text}");

    write(
        root.join("content/orphan.md"),
        "<template slot=\"aside\">\n<p>Side</p>\n</template>\n",
    );
    let engine = ViewEngine::load(&root).unwrap();
    let err = engine
        .render_content("orphan", &BTreeMap::new(), Some(None))
        .unwrap_err();
    assert!(err.to_string().contains("no layout is selected"), "{err}");
}
