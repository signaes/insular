use super::*;

#[test]
fn layout_override_via_sidecar() {
    let dir = make_temp();
    write_file(&dir, "insular.json", r#"{"layout":"base"}"#);
    write_file(&dir, "pages/index.json", r#"{"layout":"wide"}"#);
    write_file(&dir, "pages/index.html", "<p>Home</p>");
    write_file(
        &dir,
        "layouts/base.html",
        "<html><body><slot></slot></body></html>",
    );
    write_file(&dir, "layouts/wide.html", "<div><slot></slot></div>");

    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();

    let output = std::fs::read_to_string(report.out.join("index.html")).unwrap();
    assert_eq!(output, "<div><p>Home</p></div>");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn sidecar_layout_null_opts_out() {
    let dir = make_temp();
    write_file(&dir, "insular.json", r#"{"layout":"base"}"#);
    write_file(&dir, "pages/index.json", r#"{"layout":null}"#);
    write_file(&dir, "pages/index.html", "<p>Home</p>");
    write_file(
        &dir,
        "layouts/base.html",
        "<html><body><slot></slot></body></html>",
    );

    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();

    let output = std::fs::read_to_string(report.out.join("index.html")).unwrap();
    assert_eq!(output, "<p>Home</p>");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn base_url_includes_path() {
    let dir = make_temp();
    write_file(
        &dir,
        "insular.json",
        r#"{"site":{"base_url":"https://example.com/blog"}}"#,
    );
    write_file(
        &dir,
        "pages/about.html",
        "<a href=\"{{ page.url }}\">link</a>",
    );

    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();

    let output = std::fs::read_to_string(report.out.join("about/index.html")).unwrap();
    assert_eq!(
        output,
        "<a href=\"https://example.com/blog/about/\">link</a>"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn page_url_without_base_is_root_relative() {
    let dir = make_temp();
    write_file(
        &dir,
        "pages/about.html",
        "<a href=\"{{ page.url }}\">link</a>",
    );

    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();

    let output = std::fs::read_to_string(report.out.join("about/index.html")).unwrap();
    assert_eq!(output, "<a href=\"/about/\">link</a>");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn four_oh_four_keeps_filename() {
    let dir = make_temp();
    write_file(&dir, "pages/404.html", "<h1>Not found</h1>");

    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();

    assert!(report.out.join("404.html").exists());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn missing_layout_is_a_build_error() {
    let dir = make_temp();
    write_file(&dir, "insular.json", r#"{"layout":"base"}"#);
    write_file(&dir, "pages/index.html", "<p>Home</p>");

    let site = Site::load(&dir).unwrap();
    let err = site.build(&BuildOptions::default()).unwrap_err();
    assert!(matches!(err, SiteError::Diagnostics(_)));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn page_with_slot_is_an_error() {
    let dir = make_temp();
    write_file(&dir, "pages/index.html", "<slot></slot>");

    let site = Site::load(&dir).unwrap();
    let err = site.build(&BuildOptions::default()).unwrap_err();
    assert!(matches!(err, SiteError::Diagnostics(_)));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn failed_analysis_writes_nothing() {
    let dir = make_temp();
    write_file(&dir, "pages/index.html", "<p>{{ missing }}</p>");

    let site = Site::load(&dir).unwrap();
    let err = site.build(&BuildOptions::default()).unwrap_err();
    assert!(matches!(err, SiteError::Diagnostics(_)));
    assert!(!dir.join("dist").exists());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn no_clean_leaves_existing_files() {
    let dir = make_temp();
    write_file(&dir, "pages/index.html", "<p>Home</p>");
    write_file(&dir, "dist/old.txt", "old");

    let site = Site::load(&dir).unwrap();
    let options = BuildOptions {
        clean: false,
        ..Default::default()
    };
    site.build(&options).unwrap();

    assert!(dir.join("dist/old.txt").exists());

    let _ = std::fs::remove_dir_all(&dir);
}
