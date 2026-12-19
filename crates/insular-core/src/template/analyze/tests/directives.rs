//! Tests for prop inference and directive validation.

use super::*;

#[test]
fn infers_prop_names_from_text_and_attributes() {
    let template = analyze(
        "<p>{{ user.name }}</p><span class=\"{{ mode }}\"></span>",
        Path::new("page.html"),
    )
    .unwrap();

    assert_eq!(template.props, vec!["user".to_string(), "mode".to_string()]);
}

#[test]
fn excludes_each_binding_from_prop_names() {
    let template = analyze(
        "<ul><li :each=\"item in items\">{{ item.label }}</li></ul>",
        Path::new("page.html"),
    )
    .unwrap();

    assert_eq!(template.props, vec!["items".to_string()]);
}

#[test]
fn unknown_directive_is_an_error() {
    let err = analyze("<p :nope=\"x\"></p>", Path::new("page.html")).unwrap_err();
    assert!(err.to_string().contains("unknown directive `:nope`"));
}

#[test]
fn else_without_if_is_an_error() {
    let err = analyze("<p :else></p>", Path::new("page.html")).unwrap_err();
    assert!(err.to_string().contains(":else"));
}

#[test]
fn unknown_tag_without_import_renders_literally() {
    let template = analyze("<card></card>", Path::new("page.html")).unwrap();
    assert!(template.imports.is_empty());
    assert_eq!(template.roots.len(), 1);
}

#[test]
fn island_on_literal_is_an_error() {
    let err = analyze("<div :island=\"x\"></div>", Path::new("page.html")).unwrap_err();
    assert!(err.to_string().contains(":island"));
}

#[test]
fn text_directive_is_unknown() {
    let err = analyze("<p :text=\"x\"></p>", Path::new("page.html")).unwrap_err();
    assert!(err.to_string().contains(":text"));
}

#[test]
fn duplicate_prop_kebab_and_snake_is_an_error() {
    let dir = make_temp();
    write_file(&dir, "card.html", "<span></span>");
    write_file(
        &dir,
        "page.html",
        "<link rel=\"insular-import\" href=\"./card.html\"><card user-name=\"a\" user_name=\"b\"></card>",
    );

    let err = analyze(
        &std::fs::read_to_string(dir.join("page.html")).unwrap(),
        &dir.join("page.html"),
    )
    .unwrap_err();

    assert!(err.to_string().contains("user_name"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn malformed_rel_is_an_error() {
    let err = analyze(
        "<link rel=\"insular-import preload\" href=\"./x.html\">",
        Path::new("page.html"),
    )
    .unwrap_err();
    assert!(err.to_string().contains("rel"));
}
