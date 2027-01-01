use super::*;

fn manifest_with(urls: &[(&str, &str)]) -> crate::site::assets::AssetManifest {
    let urls = urls
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    crate::site::assets::AssetManifest::for_test(urls)
}

#[test]
fn rewrites_absolute_static_url() {
    let manifest = manifest_with(&[("/static/img/logo.png", "/static/img/logo.a1b2.png")]);
    let out = rewrite_urls(
        ".hero { background: url('/static/img/logo.png'); }",
        Path::new("themes/acme.css"),
        &manifest,
    );
    assert!(out.contains("url(/static/img/logo.a1b2.png)"));
}

#[test]
fn rewrites_relative_static_url() {
    let manifest = manifest_with(&[("/static/img/logo.png", "/static/img/logo.a1b2.png")]);
    let out = rewrite_urls(
        ".hero { background: url('../static/img/logo.png'); }",
        Path::new("themes/acme.css"),
        &manifest,
    );
    assert!(out.contains("url(/static/img/logo.a1b2.png)"));
}

#[test]
fn rewrites_component_asset_url() {
    let manifest = manifest_with(&[(
        "/components/card/icon.svg",
        "/components/card/icon.a1b2.svg",
    )]);
    let out = rewrite_urls(
        ".icon { background: url('/components/card/icon.svg'); }",
        Path::new("components/card/card.css"),
        &manifest,
    );
    assert!(out.contains("url(/components/card/icon.a1b2.svg)"));
}

#[test]
fn leaves_absolute_http_url_unchanged() {
    let manifest = manifest_with(&[]);
    let out = rewrite_urls(
        ".hero { background: url('https://example.com/x.png'); }",
        Path::new("themes/acme.css"),
        &manifest,
    );
    assert!(out.contains("url(https://example.com/x.png)"));
}

#[test]
fn leaves_data_uri_unchanged() {
    let manifest = manifest_with(&[]);
    let out = rewrite_urls(
        ".icon { background: url(data:image/png;base64,abc); }",
        Path::new("themes/acme.css"),
        &manifest,
    );
    assert!(out.contains("url(data:image/png;base64,abc)"));
}

#[test]
fn scope_css_prefixes_top_level_selectors() {
    let out = scope_css(".btn { color: red; }", "s-1").unwrap();
    assert!(out.contains(".s-1 .btn"));
}

#[test]
fn scope_css_preserves_nested_rules() {
    let out = scope_css(".btn { &:hover { color: blue; } }", "s-1").unwrap();
    assert!(out.contains(".s-1 .btn"));
    assert!(!out.contains(".s-1 &:hover"));
}

#[test]
fn scope_css_prefixes_media_query_rules() {
    let out = scope_css("@media screen { .btn { color: red; } }", "s-1").unwrap();
    assert!(out.contains(".s-1 .btn"));
}

#[test]
fn scope_css_leaves_keyframes_untouched() {
    let out = scope_css("@keyframes fade { from { opacity: 0; } }", "s-1").unwrap();
    assert!(out.contains("@keyframes fade"));
    assert!(!out.contains(".s-1 @keyframes"));
}

#[test]
fn rewrites_multiple_urls() {
    let manifest = manifest_with(&[
        ("/static/img/a.png", "/static/img/a.1.png"),
        ("/static/img/b.png", "/static/img/b.2.png"),
    ]);
    let out = rewrite_urls(
        "a { background: url('/static/img/a.png'); } b { background: url('/static/img/b.png'); }",
        Path::new("themes/acme.css"),
        &manifest,
    );
    assert!(out.contains("url(/static/img/a.1.png)"));
    assert!(out.contains("url(/static/img/b.2.png)"));
}

#[test]
fn rewrite_urls_covers_malformed_whitespace_escapes_and_unknown_paths() {
    let manifest = manifest_with(&[("/static/a.png", "/static/a.1.png")]);

    assert_eq!(
        rewrite_urls("url(", Path::new("themes/a.css"), &manifest),
        "url("
    );
    assert_eq!(
        rewrite_urls("url(   ", Path::new("themes/a.css"), &manifest),
        "url(   "
    );
    assert_eq!(
        rewrite_urls("url('a.png'", Path::new("themes/a.css"), &manifest),
        "url('a.png'"
    );
    assert_eq!(
        rewrite_urls("url(\"unterminated", Path::new("themes/a.css"), &manifest),
        "url(\"unterminated"
    );

    let spaced = rewrite_urls(
        "url(  '/static/a.png'  )",
        Path::new("themes/a.css"),
        &manifest,
    );
    assert_eq!(spaced, "url(/static/a.1.png)");

    let escaped = rewrite_urls(
        "url(\"/static/a\\\"b.png\")",
        Path::new("themes/a.css"),
        &manifest,
    );
    assert_eq!(escaped, "url(/static/a\\\"b.png)");

    let unknown = rewrite_urls("url('themes/x.png')", Path::new("themes/a.css"), &manifest);
    assert_eq!(unknown, "url(themes/x.png)");

    let curdir = rewrite_urls(
        "url('./static/a.png')",
        Path::new("themes/a.css"),
        &manifest,
    );
    assert!(curdir.starts_with("url("));
}

#[test]
fn scope_css_covers_at_rules_and_nested_at_rules() {
    for source in [
        "@supports (display: grid) { .btn { color: red; } }",
        "@container (min-width: 1px) { .btn { color: red; } }",
        "@layer base { .btn { color: red; } }",
    ] {
        let out = scope_css(source, "s-1").unwrap();
        assert!(out.contains(".s-1 .btn"), "{source}: {out}");
    }

    let nested = scope_css(".btn { @media screen { .inner { color: red; } } }", "s-1").unwrap();
    assert!(nested.contains(".s-1 .btn"), "{nested}");
}

#[test]
fn files_to_validate_includes_component_css_only() {
    let manifest = manifest_with(&[
        ("/components/card.css", "/components/card.h.css"),
        ("/components/card.js", "/components/card.h.js"),
        ("/static/a.css", "/static/a.h.css"),
    ]);
    let files = files_to_validate(&[], &manifest);
    assert_eq!(files, vec![PathBuf::from("components/card.css")]);
}

#[test]
fn rewrite_urls_handles_empty_css_path_and_normalize_components() {
    let manifest = manifest_with(&[("/static/a.png", "/static/a.1.png")]);
    let out = rewrite_urls("url('static/a.png')", Path::new(""), &manifest);
    assert_eq!(out, "url(/static/a.1.png)");
    assert_eq!(
        super::rewrite::normalize_relative_path(Path::new("/abs/x")),
        "abs/x"
    );
}

#[test]
fn scope_and_validation_accept_declaration_block_without_trailing_semicolon() {
    let out = scope_css(".btn { color: red }", "s-1").unwrap();
    assert!(out.contains(".s-1 .btn"));
    assert!(validate_file(Path::new("a.css"), ".btn { color: red }").is_none());
}

#[test]
fn malformed_css_reports_parse_errors_without_panicking() {
    let err = scope_css(".btn { color: red; ", "s-1").unwrap_err();
    assert!(matches!(err, CssScopeError::Parse(_)), "{err:?}");
    let diagnostic = validate_file(Path::new("a.css"), ".btn { color: red; ").unwrap();
    assert!(
        diagnostic.message.contains("CSS syntax error"),
        "{diagnostic:?}"
    );
}
