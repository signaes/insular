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
