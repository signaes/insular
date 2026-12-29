use super::*;

fn write_helper_site(dir: &Path) {
    write_file(
        dir,
        "components/card/card.html",
        "<article class=\"card\"><h2>{{ title }}</h2><slot></slot></article>",
    );
    write_file(dir, "components/card/card.css", ".card { color: red; }");
    write_file(
        dir,
        "components/badge.html",
        "<span class=\"badge\">{{ label }}</span>",
    );
    write_file(
        dir,
        "components/wrapper/wrapper.html",
        "<link rel=\"insular-import\" href=\"{{ components('badge.html') }}\">\n\
         <div class=\"wrapper\"><badge label=\"{{ label }}\"></badge><slot></slot></div>",
    );
    write_file(
        dir,
        "layouts/base.html",
        "<!DOCTYPE html><html><head><title>{{ title }}</title></head><body><main><slot></slot></main></body></html>",
    );
}

#[test]
fn markdown_content_imports_a_component_with_the_components_helper_at_any_depth() {
    let dir = make_temp();
    write_helper_site(&dir);
    write_file(
        &dir,
        "content/deep/nested/post.md",
        "---\ntitle: Deep\nlayout: base\n---\n\n# Deep\n\n\
         <link rel=\"insular-import\" href=\"{{ components('card/card.html') }}\">\n\n\
         <card title=\"From markdown\"><p>Child</p></card>\n",
    );

    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();
    let html = std::fs::read_to_string(report.out.join("deep/nested/post/index.html")).unwrap();

    assert!(html.contains(r#"data-insular-component="card""#), "{html}");
    assert!(html.contains("<h2>From markdown</h2>"), "{html}");
    assert!(html.contains("<p>Child</p>"), "{html}");

    let card_css = hashed_asset_url(&report.out, "/components/card/card.css").unwrap();
    assert!(report.out.join(card_css.trim_start_matches('/')).exists());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn html_page_imports_a_component_with_the_components_helper() {
    let dir = make_temp();
    write_helper_site(&dir);
    write_file(
        &dir,
        "pages/index.html",
        "<link rel=\"insular-import\" href=\"{{ components('card/card.html') }}\">\n\
         <card title=\"From html\"><p>Body</p></card>\n",
    );

    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();
    let html = std::fs::read_to_string(report.out.join("index.html")).unwrap();

    assert!(html.contains(r#"data-insular-component="card""#), "{html}");
    assert!(html.contains("<h2>From html</h2>"), "{html}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_component_template_imports_another_component_with_the_helper() {
    let dir = make_temp();
    write_helper_site(&dir);
    write_file(
        &dir,
        "content/post.md",
        "---\ntitle: T\nlayout: base\n---\n\n\
         <link rel=\"insular-import\" href=\"{{ components('wrapper/wrapper.html') }}\">\n\n\
         <wrapper label=\"Wrapped\"></wrapper>\n",
    );

    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();
    let html = std::fs::read_to_string(report.out.join("post/index.html")).unwrap();

    assert!(
        html.contains(r#"data-insular-component="wrapper""#),
        "{html}"
    );
    assert!(html.contains(r#"data-insular-component="badge""#), "{html}");
    assert!(html.contains(">Wrapped</span>"), "{html}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn components_helper_accepts_an_alias_name() {
    let dir = make_temp();
    write_helper_site(&dir);
    write_file(
        &dir,
        "insular.json",
        r#"{"aliases":{"my-card":"components/card/card.html"}}"#,
    );
    write_file(
        &dir,
        "pages/index.html",
        "<link rel=\"insular-import\" href=\"{{ components('my-card') }}\">\n\
         <my-card title=\"Aliased\"></my-card>\n",
    );

    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();
    let html = std::fs::read_to_string(report.out.join("index.html")).unwrap();

    assert!(
        html.contains(r#"data-insular-component="my-card""#),
        "{html}"
    );
    assert!(html.contains("<h2>Aliased</h2>"), "{html}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn check_reports_an_unknown_helper_component_at_the_markdown_line() {
    let dir = make_temp();
    write_helper_site(&dir);
    write_file(
        &dir,
        "content/post.md",
        "---\ntitle: T\nlayout: base\n---\n\nIntro\n\n\
         <link rel=\"insular-import\" href=\"{{ components('card/missing.html') }}\">\n",
    );

    let site = Site::load(&dir).unwrap();
    let diagnostics = site.check();
    let unknown = diagnostics
        .iter()
        .find(|d| d.message.contains("unknown component `card/missing.html`"))
        .expect("unknown component diagnostic");
    assert_eq!(unknown.path, PathBuf::from("content/post.md"));
    assert_eq!(unknown.line, 8, "{diagnostics:?}");

    let err = site.build(&BuildOptions::default()).unwrap_err();
    let text = err.to_string();
    assert!(text.contains("content/post.md:8:"), "{text}");
    assert!(
        text.contains("unknown component `card/missing.html`"),
        "{text}"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn site_build_expands_svg_component_and_reports_missing_svg() {
    let dir = make_temp();
    write_file(
        &dir,
        "components/icons/arrow.svg",
        r#"<?xml version="1.0" encoding="UTF-8"?>
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><title>{{ label }}</title><path d="M0 0"/></svg>"#,
    );
    write_file(&dir, "components/icons/arrow.css", "svg { color: red; }");
    write_file(
        &dir,
        "layouts/base.html",
        "<!DOCTYPE html><html><head><title>{{ title }}</title></head><body><main><slot></slot></main></body></html>",
    );
    write_file(
        &dir,
        "pages/index.html",
        "<link rel=\"insular-import\" href=\"{{ components('icons/arrow.svg') }}\">\n\
         <arrow label=\"Go\" class=\"extra\"></arrow>\n",
    );

    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();
    let html = std::fs::read_to_string(report.out.join("index.html")).unwrap();
    assert!(html.contains(r#"data-insular-component="arrow""#), "{html}");
    assert!(html.contains(r#"viewBox="0 0 24 24""#), "{html}");
    assert!(html.contains("<title>Go</title>"), "{html}");
    assert!(html.contains(r#"class="extra""#), "{html}");
    assert!(html.contains(r#"<path d="M0 0"></path>"#), "{html}");
    let css = hashed_asset_url(&report.out, "/components/icons/arrow.css").unwrap();
    assert!(report.out.join(css.trim_start_matches('/')).exists());

    write_file(
        &dir,
        "pages/missing.html",
        "<link rel=\"insular-import\" href=\"{{ components('icons/missing.svg') }}\">",
    );
    let site = Site::load(&dir).unwrap();
    let diagnostics = site.check();
    assert!(
        diagnostics
            .iter()
            .any(|d| d.message.contains("unknown component `icons/missing.svg`")),
        "{diagnostics:?}"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn site_check_reports_duplicate_svg_import() {
    let dir = make_temp();
    write_file(
        &dir,
        "components/icons/arrow.svg",
        r#"<svg viewBox="0 0 24 24"></svg>"#,
    );
    write_file(
        &dir,
        "pages/index.html",
        "<link rel=\"insular-import\" href=\"../components/icons/arrow.svg\">\n\
         <link rel=\"insular-import\" href=\"../components/icons/arrow.svg\">\n\
         <arrow></arrow>",
    );

    let site = Site::load(&dir).unwrap();
    let diagnostics = site.check();
    assert!(
        diagnostics
            .iter()
            .any(|d| d.message.contains("duplicate import for tag `arrow`")),
        "{diagnostics:?}"
    );

    let _ = std::fs::remove_dir_all(&dir);
}
