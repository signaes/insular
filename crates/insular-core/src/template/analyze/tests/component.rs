//! Tests for component invocation, scope classes, and cycles.

use super::*;

#[test]
fn local_scope_config_populates_scope_class() {
    let dir = make_temp();
    write_file(&dir, "button.config.json", r#"{"css":{"scope":"local"}}"#);
    write_file(&dir, "button.html", "<button></button>");
    write_file(
        &dir,
        "page.html",
        "<link rel=\"insular-import\" href=\"./button.html\"><button></button>",
    );

    let template = analyze(
        &std::fs::read_to_string(dir.join("page.html")).unwrap(),
        &dir.join("page.html"),
    )
    .unwrap();

    let Node::Component(call) = &template.roots[0] else {
        panic!("expected component call");
    };
    assert!(
        call.def
            .scope_class
            .as_ref()
            .unwrap()
            .starts_with("insular-component-scope-")
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn slot_without_matching_component_slot_is_an_error() {
    let dir = make_temp();
    write_file(&dir, "card.html", "<article></article>");
    write_file(
        &dir,
        "page.html",
        "<link rel=\"insular-import\" href=\"./card.html\"><card>Hi</card>",
    );

    let err = analyze(
        &std::fs::read_to_string(dir.join("page.html")).unwrap(),
        &dir.join("page.html"),
    )
    .unwrap_err();

    assert!(err.to_string().contains("default `<slot>`"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn directory_import_resolves_normal_directory_component() {
    let dir = make_temp();
    write_file(&dir, "card/card.html", "<article>Card</article>");
    write_file(
        &dir,
        "page.html",
        r#"<link rel="insular-import" href="./card"><card></card>"#,
    );

    let template = analyze(
        &std::fs::read_to_string(dir.join("page.html")).unwrap(),
        &dir.join("page.html"),
    )
    .unwrap();

    let Node::Component(call) = &template.roots[0] else {
        panic!("expected component call");
    };
    assert!(!call.def.versioned);
    assert_eq!(call.def.path, dir.join("card/card.html"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn cyclic_import_is_an_error() {
    let dir = make_temp();
    write_file(
        &dir,
        "a.html",
        "<link rel=\"insular-import\" href=\"./b.html\"><b></b>",
    );
    write_file(
        &dir,
        "b.html",
        "<link rel=\"insular-import\" href=\"./a.html\"><a></a>",
    );
    write_file(
        &dir,
        "page.html",
        "<link rel=\"insular-import\" href=\"./a.html\"><a></a>",
    );

    let err = analyze(
        &std::fs::read_to_string(dir.join("page.html")).unwrap(),
        &dir.join("page.html"),
    )
    .unwrap_err();

    assert!(err.to_string().contains("cyclic"));
    let _ = std::fs::remove_dir_all(&dir);
}
