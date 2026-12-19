use super::*;

#[test]
fn missing_markdown_asset_is_reported_by_check() {
    let dir = make_temp();
    write_file(
        &dir,
        "content/post.md",
        "# Post\n\n![Alt](img/missing.jpg)\n",
    );

    let site = Site::load(&dir).unwrap();
    let diagnostics = site.check();
    let messages: Vec<String> = diagnostics.into_iter().map(|d| d.message).collect();
    assert!(messages.iter().any(|m| m.contains("missing static asset")));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn markdown_output_emits_companion_for_markdown_and_html_pages() {
    let dir = make_temp();
    write_file(&dir, "insular.json", r#"{"markdown_output":true}"#);
    write_file(
        &dir,
        "content/blog/hello.md",
        "---\ntitle: Hello\n---\n\n# Hello\n",
    );
    write_file(&dir, "pages/about.html", "<h1>About</h1>");

    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();

    let md = std::fs::read_to_string(report.out.join("blog/hello/index.md")).unwrap();
    assert_eq!(md.trim(), "# Hello");

    let html_md = std::fs::read_to_string(report.out.join("about/index.md")).unwrap();
    assert!(html_md.contains("# About"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn content_subdirectory_becomes_collection() {
    let dir = make_temp();
    write_file(
        &dir,
        "content/blog/first.md",
        "---\ntitle: First\n---\n\nFirst post\n",
    );
    write_file(
        &dir,
        "content/blog/second.md",
        "---\ntitle: Second\n---\n\nSecond post\n",
    );
    write_file(
        &dir,
        "pages/index.html",
        "<p>{{ collections.blog[0].title }}</p><p>{{ collections.blog[1].title }}</p>",
    );

    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();

    let output = std::fs::read_to_string(report.out.join("index.html")).unwrap();
    assert_eq!(output, "<p>First</p><p>Second</p>");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn content_hashes_are_byte_reproducible() {
    let dir = make_temp();
    write_file(&dir, "static/app.css", "body{}");
    write_file(&dir, "pages/index.html", "<p>Home</p>");

    let site = Site::load(&dir).unwrap();
    site.build(&BuildOptions::default()).unwrap();
    let first = std::fs::read_to_string(dir.join("dist/assets.json")).unwrap();

    site.build(&BuildOptions::default()).unwrap();
    let second = std::fs::read_to_string(dir.join("dist/assets.json")).unwrap();

    assert_eq!(first, second);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn css_validation_reports_syntax_errors_when_enabled() {
    let dir = make_temp();
    write_file(
        &dir,
        "insular.json",
        r#"{"css": {"validate": true}, "theme": ["themes/acme.css"]}"#,
    );
    write_file(&dir, "themes/acme.css", ".btn { color: red; }");
    write_file(&dir, "pages/index.html", "<p>Home</p>");

    let site = Site::load(&dir).unwrap();
    let diagnostics = site.check();
    assert!(diagnostics.is_empty(), "{diagnostics:?}");

    write_file(&dir, "themes/acme.css", ".btn { color; }");
    let site = Site::load(&dir).unwrap();
    let diagnostics = site.check();
    assert_eq!(diagnostics.len(), 1);
    assert!(diagnostics[0].message.contains("CSS syntax error"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn css_validation_is_opt_in() {
    let dir = make_temp();
    write_file(&dir, "insular.json", r#"{"theme": ["themes/acme.css"]}"#);
    write_file(&dir, "themes/acme.css", ".btn { color; }");
    write_file(&dir, "pages/index.html", "<p>Home</p>");

    let site = Site::load(&dir).unwrap();
    let diagnostics = site.check();
    assert!(diagnostics.is_empty(), "{diagnostics:?}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn design_tokens_generate_css_file_and_link() {
    let dir = make_temp();
    write_file(
        &dir,
        "insular.json",
        r#"{"css": {"tokens": {"brand": "rebeccapurple", "radius": "0.5rem"}}}"#,
    );
    write_file(
        &dir,
        "pages/index.html",
        "<html><head></head><body><p>Home</p></body></html>",
    );

    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();

    let tokens = std::fs::read_to_string(report.out.join("insular-tokens.css")).unwrap();
    assert!(tokens.contains("--brand: rebeccapurple;"));
    assert!(tokens.contains("--radius: 0.5rem;"));

    let html = std::fs::read_to_string(report.out.join("index.html")).unwrap();
    assert!(html.contains(r#"<link rel="stylesheet" href="/insular-tokens.css">"#));

    let _ = std::fs::remove_dir_all(&dir);
}
