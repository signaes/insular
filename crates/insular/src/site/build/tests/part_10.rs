use super::*;

#[test]
fn dynamic_route_missing_sidecar_is_error() {
    let dir = make_temp();
    write_file(&dir, "pages/blog/[slug].html", "<p>{{ slug }}</p>");

    let err = match Site::load(&dir) {
        Err(err) => err,
        Ok(_) => panic!("expected error"),
    };
    assert!(matches!(err, SiteError::Index(_)));
    assert!(err.to_string().contains("sidecar"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn dynamic_route_missing_param_is_error() {
    let dir = make_temp();
    write_file(&dir, "pages/blog/[slug].html", "<p>{{ slug }}</p>");
    write_file(
        &dir,
        "pages/blog/[slug].json",
        r#"[{ "params": {}, "props": {} }]"#,
    );

    let site = Site::load(&dir).unwrap();
    let err = site.build(&BuildOptions::default()).unwrap_err();
    assert!(matches!(err, SiteError::Diagnostics(_)));
    assert!(err.to_string().contains("slug"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn dynamic_route_duplicate_param_is_error() {
    let dir = make_temp();
    write_file(&dir, "pages/blog/[slug].html", "<p>{{ slug }}</p>");
    write_file(
        &dir,
        "pages/blog/[slug].json",
        r#"[
            { "params": { "slug": "hello" } },
            { "params": { "slug": "hello" } }
        ]"#,
    );

    let site = Site::load(&dir).unwrap();
    let err = site.build(&BuildOptions::default()).unwrap_err();
    assert!(matches!(err, SiteError::Diagnostics(_)));
    assert!(err.to_string().contains("hello"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn dynamic_route_collides_with_static_page() {
    let dir = make_temp();
    write_file(&dir, "pages/blog/[slug].html", "<p>{{ slug }}</p>");
    write_file(
        &dir,
        "pages/blog/[slug].json",
        r#"[{ "params": { "slug": "about" } }]"#,
    );
    write_file(&dir, "pages/blog/about.html", "<p>Static</p>");

    let site = Site::load(&dir).unwrap();
    let err = site.build(&BuildOptions::default()).unwrap_err();
    assert!(matches!(err, SiteError::Diagnostics(_)));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn dynamic_route_invalid_slug_value_is_error() {
    let dir = make_temp();
    write_file(&dir, "pages/blog/[slug].html", "<p>{{ slug }}</p>");
    write_file(
        &dir,
        "pages/blog/[slug].json",
        r#"[{ "params": { "slug": "a/b" } }]"#,
    );

    let site = Site::load(&dir).unwrap();
    let err = site.build(&BuildOptions::default()).unwrap_err();
    assert!(matches!(err, SiteError::Diagnostics(_)));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn collection_records_are_available_in_templates() {
    let dir = make_temp();
    write_file(
        &dir,
        "collections/blog/hello-world.json",
        r#"{"title":"Hello"}"#,
    );
    write_file(
        &dir,
        "pages/index.html",
        "<p>{{ collections.blog[0].title }}</p>",
    );

    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();

    let output = std::fs::read_to_string(report.out.join("index.html")).unwrap();
    assert_eq!(output, "<p>Hello</p>");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn collection_records_are_sorted_by_filename() {
    let dir = make_temp();
    write_file(&dir, "collections/blog/b.json", r#"{"title":"B"}"#);
    write_file(&dir, "collections/blog/a.json", r#"{"title":"A"}"#);
    write_file(
        &dir,
        "pages/index.html",
        "<p>{{ collections.blog[0].title }}</p><p>{{ collections.blog[1].title }}</p>",
    );

    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();

    let output = std::fs::read_to_string(report.out.join("index.html")).unwrap();
    assert_eq!(output, "<p>A</p><p>B</p>");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn collection_record_array_is_an_error() {
    let dir = make_temp();
    write_file(&dir, "collections/blog/post.json", r#"[]"#);
    write_file(
        &dir,
        "pages/index.html",
        "<p>{{ collections.blog[0].title }}</p>",
    );

    let err = match Site::load(&dir) {
        Err(err) => err,
        Ok(_) => panic!("expected error"),
    };
    assert!(matches!(err, SiteError::Diagnostics(_)));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn data_and_collection_with_same_name_are_independent() {
    let dir = make_temp();
    write_file(&dir, "data/nav.json", r#"{"from":"data"}"#);
    write_file(
        &dir,
        "collections/nav/item.json",
        r#"{"from":"collection"}"#,
    );
    write_file(
        &dir,
        "pages/index.html",
        "<p>{{ nav.from }}</p><p>{{ collections.nav[0].from }}</p>",
    );

    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();

    let output = std::fs::read_to_string(report.out.join("index.html")).unwrap();
    assert_eq!(output, "<p>data</p><p>collection</p>");

    let _ = std::fs::remove_dir_all(&dir);
}
