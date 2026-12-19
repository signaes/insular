use super::*;

#[test]
fn design_md_generates_token_css_with_typography() {
    let dir = make_temp();
    write_file(
        &dir,
        "DESIGN.md",
        r#"---
colors:
  primary: '#1A1C2E'
typography:
  body-md:
    fontFamily: 'Public Sans'
    fontSize: 1rem
---
# Design system
"#,
    );
    write_file(
        &dir,
        "pages/index.html",
        "<html><head></head><body><p>Home</p></body></html>",
    );

    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();

    let tokens = std::fs::read_to_string(report.out.join("insular-tokens.css")).unwrap();
    assert!(tokens.contains("--color-primary: #1A1C2E;"));
    assert!(tokens.contains("--typography-body-md-font-family:"));
    assert!(tokens.contains("--typography-body-md-font-size: 1rem;"));
    assert!(tokens.contains("--typography-body-md-font-weight: 400;"));

    let html = std::fs::read_to_string(report.out.join("index.html")).unwrap();
    assert!(html.contains(r#"<link rel="stylesheet" href="/insular-tokens.css">"#));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn design_md_and_css_tokens_layer() {
    let dir = make_temp();
    write_file(
        &dir,
        "insular.json",
        r#"{"css": {"tokens": {"brand": "rebeccapurple"}}}"#,
    );
    write_file(
        &dir,
        "DESIGN.md",
        r#"---
colors:
  primary: '#1A1C2E'
---
# Design system
"#,
    );
    write_file(
        &dir,
        "pages/index.html",
        "<html><head></head><body><p>Home</p></body></html>",
    );

    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();

    let tokens = std::fs::read_to_string(report.out.join("insular-tokens.css")).unwrap();
    let design_offset = tokens.find("--color-primary: #1A1C2E;").unwrap();
    let css_tokens_offset = tokens.find("--brand: rebeccapurple;").unwrap();
    assert!(
        css_tokens_offset < design_offset,
        "css.tokens should come before DESIGN.md tokens so DESIGN.md wins"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn design_md_config_path_overrides_default() {
    let dir = make_temp();
    write_file(
        &dir,
        "insular.json",
        r#"{"design": {"system": "brand/DESIGN.md"}}"#,
    );
    write_file(
        &dir,
        "brand/DESIGN.md",
        r#"---
colors:
  brand: '#BADA55'
---
# Brand design
"#,
    );
    write_file(
        &dir,
        "DESIGN.md",
        r#"---
colors:
  brand: '#DEADBEEF'
---
# Default design
"#,
    );
    write_file(
        &dir,
        "pages/index.html",
        "<html><head></head><body><p>Home</p></body></html>",
    );

    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();

    let tokens = std::fs::read_to_string(report.out.join("insular-tokens.css")).unwrap();
    assert!(tokens.contains("--color-brand: #BADA55;"));
    assert!(!tokens.contains("#DEADBEEF"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn invalid_design_md_reports_diagnostic() {
    let dir = make_temp();
    write_file(
        &dir,
        "DESIGN.md",
        r#"---
typography:
  body-md: not-a-mapping
---
# Design system
"#,
    );
    write_file(
        &dir,
        "pages/index.html",
        "<html><head></head><body><p>Home</p></body></html>",
    );

    let site = Site::load(&dir).unwrap();
    let result = site.build(&BuildOptions::default());
    let err = result.expect_err("build should fail with invalid DESIGN.md");
    let msg = format!("{err}");
    assert!(msg.contains("DESIGN.md"), "{msg}");
    assert!(msg.contains("typography"), "{msg}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn rewrites_static_urls_in_theme_css() {
    let dir = make_temp();
    write_file(&dir, "insular.json", r#"{"theme": ["themes/acme.css"]}"#);
    write_file(&dir, "static/img/logo.png", "PNG");
    write_file(
        &dir,
        "themes/acme.css",
        ".hero { background: url('/static/img/logo.png'); }",
    );
    write_file(
        &dir,
        "pages/index.html",
        "<html><head></head><body><p>Home</p></body></html>",
    );

    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();

    let css = std::fs::read_to_string(report.out.join("themes/acme.css")).unwrap();
    assert!(!css.contains("/static/img/logo.png"));
    assert!(css.contains("/static/img/logo."));

    let _ = std::fs::remove_dir_all(&dir);
}
