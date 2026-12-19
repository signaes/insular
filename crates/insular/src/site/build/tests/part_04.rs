use super::*;

#[test]
fn two_builds_are_byte_identical() {
    let dir = make_temp();
    write_file(&dir, "pages/about.html", "<h1>{{ title }}</h1>");
    write_file(&dir, "pages/about.json", r#"{"title":"About"}"#);
    write_file(&dir, "pages/index.html", "<p>Home</p>");

    let site = Site::load(&dir).unwrap();
    site.build(&BuildOptions::default()).unwrap();

    let first_index = std::fs::read_to_string(dir.join("dist/index.html")).unwrap();
    let first_about = std::fs::read_to_string(dir.join("dist/about/index.html")).unwrap();

    site.build(&BuildOptions::default()).unwrap();

    let second_index = std::fs::read_to_string(dir.join("dist/index.html")).unwrap();
    let second_about = std::fs::read_to_string(dir.join("dist/about/index.html")).unwrap();

    assert_eq!(first_index, second_index);
    assert_eq!(first_about, second_about);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn refuses_out_with_git_directory() {
    let dir = make_temp();
    write_file(&dir, "pages/index.html", "<p>Home</p>");
    std::fs::create_dir_all(dir.join("dist/.git")).unwrap();

    let site = Site::load(&dir).unwrap();
    let err = site.build(&BuildOptions::default()).unwrap_err();
    assert!(matches!(err, SiteError::Io(_)));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn check_clean_site_returns_empty() {
    let dir = make_temp();
    write_file(&dir, "pages/index.html", "<p>Home</p>");

    let site = Site::load(&dir).unwrap();
    assert!(site.check().is_empty());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn lenient_prop_check_allows_missing_props() {
    let dir = make_temp();
    write_file(&dir, "insular.json", r#"{"prop_check":"lenient"}"#);
    write_file(&dir, "pages/index.html", "<p>{{ missing }}</p>");

    let site = Site::load(&dir).unwrap();
    assert!(site.check().is_empty());
    site.build(&BuildOptions::default()).unwrap();

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn component_unknown_prop_is_lenient() {
    let dir = make_temp();
    write_file(&dir, "components/card.html", "<span>{{ unknown }}</span>");
    write_file(
        &dir,
        "pages/index.html",
        "<link rel=\"insular-import\" href=\"../components/card.html\"><card></card>",
    );

    let site = Site::load(&dir).unwrap();
    let diagnostics = site.check();
    assert!(diagnostics.is_empty(), "{diagnostics:?}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn duplicate_import_in_page_reports_both_locations() {
    let dir = make_temp();
    write_file(&dir, "components/card.html", "<span></span>");
    write_file(
        &dir,
        "pages/index.html",
        "<link rel=\"insular-import\" href=\"../components/card.html\"><link rel=\"insular-import\" href=\"../components/card.html\"><card></card>",
    );

    let site = Site::load(&dir).unwrap();
    let diagnostics = site.check();
    assert!(!diagnostics.is_empty());

    let text: String = diagnostics
        .iter()
        .map(|d| {
            format!(
                "{}:{}:{}: {}",
                d.path.display(),
                d.line,
                d.column,
                d.message
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    assert!(text.contains("duplicate import for tag `card`"));
    assert!(text.contains("first imported at"));
    assert!(text.contains("pages/index.html"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn sidecar_not_object_is_an_error() {
    let dir = make_temp();
    write_file(&dir, "pages/index.html", "<p>Home</p>");
    write_file(&dir, "pages/index.json", "[]");

    let site = Site::load(&dir).unwrap();
    let err = site.build(&BuildOptions::default()).unwrap_err();
    assert!(matches!(err, SiteError::Diagnostics(_)));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn layout_slot_fallback_renders() {
    let dir = make_temp();
    write_file(&dir, "insular.json", r#"{"layout":"base"}"#);
    write_file(&dir, "pages/index.html", "<p>Home</p>");
    write_file(
        &dir,
        "layouts/base.html",
        "<html><body><slot></slot><slot name=\"aside\"><p>Default</p></slot></body></html>",
    );

    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();

    let output = std::fs::read_to_string(report.out.join("index.html")).unwrap();
    assert_eq!(
        output,
        "<html><body><p>Home</p><p>Default</p></body></html>"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn pretty_page_collision_is_an_error() {
    let dir = make_temp();
    write_file(&dir, "pages/about.html", "<p>A</p>");
    write_file(&dir, "pages/about/index.html", "<p>B</p>");

    let site = Site::load(&dir).unwrap();
    let err = site.build(&BuildOptions::default()).unwrap_err();
    assert!(matches!(err, SiteError::Diagnostics(_)));

    let _ = std::fs::remove_dir_all(&dir);
}
