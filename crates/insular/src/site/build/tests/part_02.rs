use super::*;

#[test]
fn multiple_theme_links_preserve_declared_order() {
    let dir = make_temp();
    write_file(
        &dir,
        "insular.json",
        r#"{"theme": ["themes/primitives.css", "themes/acme.css"]}"#,
    );
    write_file(&dir, "themes/primitives.css", ":root { --a: 1; }");
    write_file(&dir, "themes/acme.css", ":root { --b: 2; }");
    write_file(
        &dir,
        "pages/index.html",
        "<html><head></head><body><p>Home</p></body></html>",
    );

    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();

    let output = std::fs::read_to_string(report.out.join("index.html")).unwrap();
    let primitives_pos = output.find("/themes/primitives.css").unwrap();
    let acme_pos = output.find("/themes/acme.css").unwrap();
    assert!(primitives_pos < acme_pos);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn generated_component_renders_with_and_without_theme_overrides() {
    let dir = make_temp();
    write_file(&dir, "insular.json", r#"{"theme": ["themes/acme.css"]}"#);
    write_file(
        &dir,
        "themes/acme.css",
        ":root { --color-text-primary: #f90; }",
    );
    write_file(
        &dir,
        "components/my-card/my-card.html",
        "<div class=\"my-card\"><p>{{ message }}</p></div>",
    );
    write_file(
        &dir,
        "components/my-card/my-card.css",
        ".my-card { color: var(--my-card-color, var(--color-text-primary)); }",
    );
    write_file(
        &dir,
        "pages/index.html",
        "<link rel=\"insular-import\" href=\"../components/my-card/my-card.html\"><my-card message=\"hi\"></my-card>",
    );

    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();

    let css_url = hashed_asset_url(&report.out, "/components/my-card/my-card.css").unwrap();

    let output = std::fs::read_to_string(report.out.join("index.html")).unwrap();
    assert!(output.contains("<link rel=\"stylesheet\" href=\"/themes/acme.css\">"));
    assert!(output.contains(&format!("<link rel=\"stylesheet\" href=\"{css_url}\">")));
    assert!(
        output
            .contains("<div class=\"my-card\" data-insular-component=\"my-card\"><p>hi</p></div>")
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn local_scope_component_adds_scope_class_and_prefixes_css() {
    let dir = make_temp();
    write_file(
        &dir,
        "components/button/button.config.json",
        r#"{"css":{"scope":"local"}}"#,
    );
    write_file(
        &dir,
        "components/button/button.html",
        "<button class=\"btn\">Click</button>",
    );
    write_file(
        &dir,
        "components/button/button.css",
        ".btn { color: red; } .btn:hover { color: blue; }",
    );
    write_file(
        &dir,
        "pages/index.html",
        "<link rel=\"insular-import\" href=\"../components/button/button.html\"><button></button>",
    );

    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();

    let output = std::fs::read_to_string(report.out.join("index.html")).unwrap();
    assert!(output.contains("data-insular-component=\"button\""));
    assert!(output.contains("insular-component-scope-"));
    assert!(output.contains("class=\"btn insular-component-scope-"));

    let css_url = hashed_asset_url(&report.out, "/components/button/button.css").unwrap();
    let css = std::fs::read_to_string(report.out.join(css_url.trim_start_matches('/'))).unwrap();
    assert!(css.contains(".insular-component-scope-"));
    assert!(css.contains(".btn"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn missing_theme_file_produces_diagnostic() {
    let dir = make_temp();
    write_file(&dir, "insular.json", r#"{"theme": ["themes/missing.css"]}"#);
    write_file(&dir, "pages/index.html", "<p>Home</p>");

    let site = Site::load(&dir).unwrap();
    let err = site.build(&BuildOptions::default()).unwrap_err();
    assert!(matches!(err, SiteError::Diagnostics(_)));
    let message = err.to_string();
    assert!(message.contains("themes/missing.css"));
    assert!(message.contains("does not exist"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn refuses_outside_out() {
    let dir = make_temp();
    write_file(&dir, "pages/index.html", "<p>Home</p>");

    let site = Site::load(&dir).unwrap();
    let options = BuildOptions {
        out: Some(PathBuf::from("..")),
        ..Default::default()
    };

    let err = site.build(&options).unwrap_err();
    assert!(matches!(err, SiteError::Io(_)));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn strict_prop_check_reports_missing_prop() {
    let dir = make_temp();
    write_file(&dir, "pages/index.html", "<h1>{{ title }}</h1>");

    let site = Site::load(&dir).unwrap();
    let diagnostics = site.check();

    assert_eq!(diagnostics.len(), 1);
    assert!(diagnostics[0].message.contains("missing prop `title`"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn strict_null_prop_is_supplied() {
    let dir = make_temp();
    write_file(
        &dir,
        "pages/index.html",
        "<h1 :if=\"title\">{{ title }}</h1>",
    );
    write_file(&dir, "pages/index.json", r#"{"title":null}"#);

    let site = Site::load(&dir).unwrap();
    let diagnostics = site.check();

    assert!(diagnostics.is_empty());

    let _ = std::fs::remove_dir_all(&dir);
}
