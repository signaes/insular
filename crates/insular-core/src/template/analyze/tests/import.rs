//! Tests for component import resolution.

use super::*;

#[test]
fn imports_resolve_component_tags() {
    let dir = make_temp();
    write_file(&dir, "card.html", "<article>{{ title }}</article>");
    write_file(
        &dir,
        "page.html",
        "<link rel=\"insular-import\" href=\"./card.html\"><card title=\"Hi\"></card>",
    );

    let template = analyze(
        &std::fs::read_to_string(dir.join("page.html")).unwrap(),
        &dir.join("page.html"),
    )
    .unwrap();

    assert!(template.imports.contains_key("card"));
    assert!(template.props.is_empty());
    assert_eq!(
        template.imports["card"].template.props,
        vec!["title".to_string()]
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn self_closing_component_call_works() {
    let dir = make_temp();
    write_file(
        &dir,
        "avatar.html",
        "<img src=\"{{ src }}\" alt=\"{{ alt }}\" />",
    );
    write_file(
        &dir,
        "page.html",
        "<link rel=\"insular-import\" href=\"./avatar.html\"><avatar src=\"{{ user.photo }}\" alt=\"{{ user.name }}\" />",
    );

    let template = analyze(
        &std::fs::read_to_string(dir.join("page.html")).unwrap(),
        &dir.join("page.html"),
    )
    .unwrap();

    assert!(template.imports.contains_key("avatar"));
    assert_eq!(template.props, vec!["user".to_string()]);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn duplicate_import_is_an_error() {
    let dir = make_temp();
    write_file(&dir, "card.html", "<span></span>");
    write_file(
        &dir,
        "page.html",
        "<link rel=\"insular-import\" href=\"./card.html\"><link rel=\"insular-import\" href=\"./card.html\">",
    );

    let err = analyze(
        &std::fs::read_to_string(dir.join("page.html")).unwrap(),
        &dir.join("page.html"),
    )
    .unwrap_err();

    let text = err.to_string();
    assert!(text.contains("duplicate import for tag `card`"));
    assert!(text.contains("first imported at"));
    assert!(text.contains("page.html"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn import_as_renames_tag() {
    let dir = make_temp();
    write_file(&dir, "card.html", "<article>{{ title }}</article>");
    write_file(
        &dir,
        "page.html",
        "<link rel=\"insular-import\" href=\"./card.html\" as=\"my-card\"><my-card title=\"Hi\"></my-card>",
    );

    let template = analyze(
        &std::fs::read_to_string(dir.join("page.html")).unwrap(),
        &dir.join("page.html"),
    )
    .unwrap();

    assert!(template.imports.contains_key("my-card"));
    assert!(!template.imports.contains_key("card"));
    assert_eq!(
        template.imports["my-card"].template.props,
        vec!["title".to_string()]
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn import_as_rejects_html_element_name() {
    let dir = make_temp();
    write_file(&dir, "card.html", "<span></span>");
    write_file(
        &dir,
        "page.html",
        "<link rel=\"insular-import\" href=\"./card.html\" as=\"button\"><button></button>",
    );

    let err = analyze(
        &std::fs::read_to_string(dir.join("page.html")).unwrap(),
        &dir.join("page.html"),
    )
    .unwrap_err();

    assert!(err.to_string().contains("standard HTML element"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn import_requires_href_and_href_value() {
    let err = analyze(r#"<link rel="insular-import">"#, Path::new("page.html")).unwrap_err();
    assert!(err.to_string().contains("missing required `href`"));

    let err = analyze(
        r#"<link rel="insular-import" href>"#,
        Path::new("page.html"),
    )
    .unwrap_err();
    assert!(err.to_string().contains("must have a value"));
}

#[test]
fn import_as_rejects_empty_invalid_and_reserved_prefix_names() {
    let cases = [
        ("", "must not be empty"),
        ("bad name", "whitespace or path separators"),
        ("insular-card", "must not start with `insular-`"),
    ];

    for (name, expected) in cases {
        let source = format!(r#"<link rel="insular-import" href="./x.html" as="{name}">"#);
        let err = analyze(&source, Path::new("page.html")).unwrap_err();
        assert!(err.to_string().contains(expected), "{name}: {err}");
    }
}

#[test]
fn directory_import_as_renames_tag() {
    let dir = make_temp();
    write_file(&dir, "card/card.html", "<article>Card</article>");
    write_file(
        &dir,
        "page.html",
        r#"<link rel="insular-import" href="./card" as="my-card"><my-card></my-card>"#,
    );

    let template = analyze(
        &std::fs::read_to_string(dir.join("page.html")).unwrap(),
        &dir.join("page.html"),
    )
    .unwrap();
    assert!(template.imports.contains_key("my-card"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn directory_import_errors_are_reported() {
    let dir = make_temp();
    write_file(&dir, "card/card.html", "<article>Card</article>");
    write_file(
        &dir,
        "page.html",
        r#"<link rel="insular-import" href="./card"><link rel="insular-import" href="./card"><card></card>"#,
    );
    let err = analyze(
        &std::fs::read_to_string(dir.join("page.html")).unwrap(),
        &dir.join("page.html"),
    )
    .unwrap_err();
    assert!(err.to_string().contains("duplicate import for tag `card`"));

    write_file(
        &dir,
        "cycle/cycle.html",
        r#"<link rel="insular-import" href="."><cycle></cycle>"#,
    );
    write_file(
        &dir,
        "cycle_page.html",
        r#"<link rel="insular-import" href="./cycle"><cycle></cycle>"#,
    );
    let err = analyze(
        &std::fs::read_to_string(dir.join("cycle_page.html")).unwrap(),
        &dir.join("cycle_page.html"),
    )
    .unwrap_err();
    assert!(err.to_string().contains("cyclic import `cycle`"));

    let broken_dir = dir.join("broken");
    std::fs::create_dir_all(&broken_dir).unwrap();
    std::fs::write(broken_dir.join("broken.html"), [0xff, 0xfe]).unwrap();
    write_file(
        &dir,
        "broken_page.html",
        r#"<link rel="insular-import" href="./broken"><broken></broken>"#,
    );
    let err = analyze(
        &std::fs::read_to_string(dir.join("broken_page.html")).unwrap(),
        &dir.join("broken_page.html"),
    )
    .unwrap_err();
    assert!(err.to_string().contains("cannot read import `broken`"));

    std::fs::write(dir.join("bad.html"), [0xff, 0xfe]).unwrap();
    write_file(
        &dir,
        "bad_page.html",
        r#"<link rel="insular-import" href="./bad.html"><bad></bad>"#,
    );
    let err = analyze(
        &std::fs::read_to_string(dir.join("bad_page.html")).unwrap(),
        &dir.join("bad_page.html"),
    )
    .unwrap_err();
    assert!(err.to_string().contains("cannot read import `bad`"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn directory_without_matching_html_falls_back_to_file_import() {
    let dir = make_temp();
    write_file(&dir, "empty/other.html", "<span></span>");
    write_file(
        &dir,
        "page.html",
        r#"<link rel="insular-import" href="./empty"><empty></empty>"#,
    );

    let err = analyze(
        &std::fs::read_to_string(dir.join("page.html")).unwrap(),
        &dir.join("page.html"),
    )
    .unwrap_err();
    assert!(err.to_string().contains("cannot read import `empty`"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn import_as_rejects_reserved_name() {
    let dir = make_temp();
    write_file(&dir, "card.html", "<span></span>");
    write_file(
        &dir,
        "page.html",
        "<link rel=\"insular-import\" href=\"./card.html\" as=\"template\"><template></template>",
    );

    let err = analyze(
        &std::fs::read_to_string(dir.join("page.html")).unwrap(),
        &dir.join("page.html"),
    )
    .unwrap_err();

    assert!(err.to_string().contains("reserved"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn missing_import_file_reports_diagnostic() {
    let dir = make_temp();
    let err = analyze(
        "<link rel=\"insular-import\" href=\"./missing.html\">",
        &dir.join("page.html"),
    )
    .unwrap_err();
    assert!(err.to_string().contains("cannot read import"), "{err}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn precompiled_component_source_is_used() {
    let dir = make_temp();
    write_file(
        &dir,
        "page.html",
        r#"<link rel="insular-import" href="./card.tsx"><card></card>"#,
    );
    let aliases = Aliases::new().with_precompiled(dir.join("card.tsx"), "<article>Card</article>");
    let template = analyze_with_aliases(
        &std::fs::read_to_string(dir.join("page.html")).unwrap(),
        &dir.join("page.html"),
        &aliases,
    )
    .unwrap();
    assert!(template.imports.contains_key("card"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn precompiled_state_is_default_and_explicit_state_wins() {
    let dir = make_temp();
    write_file(
        &dir,
        "default.html",
        r#"<link rel="insular-import" href="./card.tsx"><card></card>"#,
    );
    write_file(
        &dir,
        "explicit.html",
        r#"<link rel="insular-import" href="./card.tsx"><card state="explicit"></card>"#,
    );
    let aliases = Aliases::new()
        .with_precompiled(dir.join("card.tsx"), "<p>{{ state }}</p>")
        .with_precompiled_state(dir.join("card.tsx"), "fallback");
    let default = analyze_with_aliases(
        &std::fs::read_to_string(dir.join("default.html")).unwrap(),
        &dir.join("default.html"),
        &aliases,
    )
    .unwrap();
    let default_html = crate::template::render::render(
        &default,
        &std::collections::BTreeMap::new(),
        &crate::template::ast::AnalyzedSlots::default(),
    );
    assert_eq!(
        default_html,
        r#"<p data-insular-component="card">fallback</p>"#
    );
    let explicit = analyze_with_aliases(
        &std::fs::read_to_string(dir.join("explicit.html")).unwrap(),
        &dir.join("explicit.html"),
        &aliases,
    )
    .unwrap();
    let explicit_html = crate::template::render::render(
        &explicit,
        &std::collections::BTreeMap::new(),
        &crate::template::ast::AnalyzedSlots::default(),
    );
    assert_eq!(
        explicit_html,
        r#"<p data-insular-component="card">explicit</p>"#
    );
    let _ = std::fs::remove_dir_all(&dir);
}
