use super::*;

fn diagnostics_text(err: SiteError) -> String {
    err.to_string()
}

#[test]
fn build_reports_html_read_and_orphan_slot_errors() {
    let dir = make_temp();
    write_file(&dir, "pages/index.html", "<p>Hi</p>");
    let site = Site::load(&dir).unwrap();
    std::fs::remove_file(dir.join("pages/index.html")).unwrap();
    let err = site.build(&BuildOptions::default()).unwrap_err();
    assert!(
        diagnostics_text(err).contains("cannot read file"),
        "expected read error"
    );
    let _ = std::fs::remove_dir_all(&dir);

    let dir = make_temp();
    write_file(
        &dir,
        "pages/slots.html",
        r#"<template slot="header"><span>H</span></template><p>Hi</p>"#,
    );
    let site = Site::load(&dir).unwrap();
    let err = site.build(&BuildOptions::default()).unwrap_err();
    assert!(diagnostics_text(err).contains("no layout is selected"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn build_treats_comment_before_layout_as_not_full_document() {
    let dir = make_temp();
    write_file(&dir, "layouts/base.html", "<main><slot></slot></main>");
    write_file(&dir, "pages/index.html", "<!-- comment --><p>Hi</p>");
    write_file(&dir, "insular.json", r#"{"layout":"base"}"#);
    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();
    let output = std::fs::read_to_string(report.out.join("index.html")).unwrap();
    assert!(output.contains("<main>"), "{output}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn build_reports_markdown_render_errors() {
    let dir = make_temp();
    write_file(&dir, "content/post.md", "# Post\n");
    let site = Site::load(&dir).unwrap();
    std::fs::remove_file(dir.join("content/post.md")).unwrap();
    let err = site.build(&BuildOptions::default()).unwrap_err();
    assert!(diagnostics_text(err).contains("cannot read file"));
    let _ = std::fs::remove_dir_all(&dir);

    let dir = make_temp();
    write_file(&dir, "content/post.md", "# Post\n");
    let site = Site::load(&dir).unwrap();
    write_file(&dir, "content/post.md", "---\nlayout: [\n---\n\nBody\n");
    let err = site.build(&BuildOptions::default()).unwrap_err();
    assert!(diagnostics_text(err).contains("invalid YAML frontmatter"));
    let _ = std::fs::remove_dir_all(&dir);

    let dir = make_temp();
    write_file(&dir, "content/post.md", "# Post\n");
    write_file(&dir, "content/post.json", "{bad");
    let site = Site::load(&dir).unwrap();
    let err = site.build(&BuildOptions::default()).unwrap_err();
    assert!(diagnostics_text(err).contains("sidecar JSON error"));
    let _ = std::fs::remove_dir_all(&dir);

    let dir = make_temp();
    write_file(&dir, "content/post.md", "# Post\n");
    write_file(&dir, "content/post.json", r#"{"site":{}}"#);
    let site = Site::load(&dir).unwrap();
    let err = site.build(&BuildOptions::default()).unwrap_err();
    assert!(diagnostics_text(err).contains("reserved prop name `site`"));
    let _ = std::fs::remove_dir_all(&dir);

    let dir = make_temp();
    write_file(&dir, "content/post.md", "---\nlayout: 5\n---\n\nBody\n");
    let site = Site::load(&dir).unwrap();
    let err = site.build(&BuildOptions::default()).unwrap_err();
    assert!(diagnostics_text(err).contains("frontmatter `layout` must be a string or null"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn build_markdown_layout_selection_covers_sidecar_null_and_missing_layout() {
    let dir = make_temp();
    write_file(&dir, "layouts/base.html", "<main><slot></slot></main>");
    write_file(&dir, "insular.json", r#"{"layout":"base"}"#);
    write_file(
        &dir,
        "content/post.md",
        "---\nlayout: null\n---\n\n# Post\n",
    );
    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();
    let output = std::fs::read_to_string(report.out.join("post/index.html")).unwrap();
    assert!(!output.contains("<main>"), "{output}");
    let _ = std::fs::remove_dir_all(&dir);

    let dir = make_temp();
    write_file(&dir, "layouts/base.html", "<main><slot></slot></main>");
    write_file(&dir, "content/post.md", "# Post\n");
    write_file(&dir, "content/post.json", r#"{"layout":"base"}"#);
    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();
    let output = std::fs::read_to_string(report.out.join("post/index.html")).unwrap();
    assert!(output.contains("<main>"), "{output}");
    let _ = std::fs::remove_dir_all(&dir);

    let dir = make_temp();
    write_file(&dir, "insular.json", r#"{"layout":"missing"}"#);
    write_file(&dir, "content/post.md", "# Post\n");
    let site = Site::load(&dir).unwrap();
    let err = site.build(&BuildOptions::default()).unwrap_err();
    assert!(diagnostics_text(err).contains("missing layout `missing`"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn build_reports_markdown_html_and_missing_asset_errors() {
    for with_layout in [false, true] {
        let dir = make_temp();
        write_file(&dir, "content/doc.md", "<!DOCTYPE html>\n");
        if with_layout {
            write_file(&dir, "layouts/base.html", "<main><slot></slot></main>");
            write_file(&dir, "insular.json", r#"{"layout":"base"}"#);
        }
        let site = Site::load(&dir).unwrap();
        let err = site.build(&BuildOptions::default()).unwrap_err();
        assert!(diagnostics_text(err).contains("markdown HTML error"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    let dir = make_temp();
    write_file(
        &dir,
        "pages/index.html",
        r#"<img src="{{ static('missing.png') }}">"#,
    );
    let site = Site::load(&dir).unwrap();
    let err = site.build(&BuildOptions::default()).unwrap_err();
    assert!(
        diagnostics_text(err).contains("missing static asset `missing.png`"),
        "expected missing asset diagnostic"
    );
    let _ = std::fs::remove_dir_all(&dir);

    let dir = make_temp();
    write_file(&dir, "content/post.md", "![Alt](missing.png)\n");
    let site = Site::load(&dir).unwrap();
    let err = site.build(&BuildOptions::default()).unwrap_err();
    assert!(diagnostics_text(err).contains("missing static asset"));
    let _ = std::fs::remove_dir_all(&dir);
}
