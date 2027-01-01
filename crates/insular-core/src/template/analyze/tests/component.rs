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
fn invalid_component_config_reports_located_diagnostics() {
    let cases = [
        ("{", 1, vec![(1, 2, "invalid component config JSON")]),
        ("[]", 1, vec![(1, 1, "must be a JSON object")]),
        (
            r#"{"css":{"scope":"outer-space"}}"#,
            1,
            vec![(1, 17, "unknown css scope `outer-space`")],
        ),
        (
            r#"{"css":{"scope":1}}"#,
            1,
            vec![(1, 17, "css.scope` has wrong type")],
        ),
        (
            r#"{"extra":1}"#,
            1,
            vec![(1, 2, "unknown component config key `extra`")],
        ),
        (
            "{\n  \"css\": {\n    \"scope\": \"bad\"\n  },\n  \"extra\": true\n}",
            2,
            vec![
                (3, 14, "unknown css scope `bad`"),
                (5, 3, "unknown component config key `extra`"),
            ],
        ),
    ];

    for (config_source, expected_count, expected_findings) in cases {
        let dir = make_temp();
        write_file(&dir, "card.html", "<article>Card</article>");
        write_file(&dir, "card.config.json", config_source);
        let page = "<link rel=\"insular-import\" href=\"./card.html\">\n<card></card>";
        write_file(&dir, "page.html", page);

        let err = analyze(page, &dir.join("page.html")).unwrap_err();
        assert_eq!(
            err.diagnostics.len(),
            expected_count,
            "{config_source}: {:?}",
            err.diagnostics
        );
        let config_path = dir.join("card.config.json");
        for (diagnostic, (line, column, fragment)) in err.diagnostics.iter().zip(expected_findings)
        {
            assert!(diagnostic.path.starts_with(&dir), "{config_source}");
            assert_eq!(
                diagnostic.path.file_name(),
                config_path.file_name(),
                "{config_source}"
            );
            assert_eq!(
                (diagnostic.line, diagnostic.column),
                (line, column),
                "{config_source}: {}",
                diagnostic.message
            );
            assert!(
                diagnostic.message.contains(fragment),
                "{config_source}: {}",
                diagnostic.message
            );
        }

        let _ = std::fs::remove_dir_all(&dir);
    }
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

#[test]
fn island_component_without_element_root_reports_a_located_diagnostic() {
    let cases = [
        ("text only", "Hello", true),
        ("empty", "", true),
        ("comment only", "<!-- note -->", true),
        ("element root", "<article>Hi</article>", false),
        (
            "leading text with element root",
            "Hello <article>Hi</article>",
            false,
        ),
    ];

    for (name, component_source, expect_error) in cases {
        let dir = make_temp();
        write_file(&dir, "card.html", component_source);
        let page = "<link rel=\"insular-import\" href=\"./card.html\">\n<card :island=\"user-card\"></card>";
        write_file(&dir, "page.html", page);

        let result = analyze(page, &dir.join("page.html"));

        match result {
            Ok(_) => assert!(!expect_error, "{name}: expected an element root diagnostic"),
            Err(err) => {
                assert!(expect_error, "{name}: unexpected error: {err}");
                assert_eq!(err.diagnostics.len(), 1, "{name}: {:?}", err.diagnostics);
                let diagnostic = &err.diagnostics[0];
                assert_eq!(diagnostic.path, dir.join("page.html"), "{name}");
                assert_eq!(diagnostic.line, 2, "{name}");
                assert!(diagnostic.column > 0, "{name}");
                assert!(
                    diagnostic.message.contains("element root"),
                    "{name}: {}",
                    diagnostic.message
                );
                assert!(
                    diagnostic.message.contains("card"),
                    "{name}: {}",
                    diagnostic.message
                );
            }
        }

        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn island_component_element_root_follows_delegated_components() {
    let dir = make_temp();
    write_file(&dir, "text.html", "Just text");
    write_file(&dir, "box.html", "<p>Boxed</p>");
    write_file(
        &dir,
        "text-wrapper.html",
        "<link rel=\"insular-import\" href=\"./text.html\"><text></text>",
    );
    write_file(
        &dir,
        "box-wrapper.html",
        "<link rel=\"insular-import\" href=\"./box.html\"><box></box>",
    );

    let text_page = "<link rel=\"insular-import\" href=\"./text-wrapper.html\">\n<text-wrapper :island=\"text\"></text-wrapper>";
    let err = analyze(text_page, &dir.join("text-page.html")).unwrap_err();
    assert!(
        err.diagnostics[0].message.contains("element root"),
        "{:?}",
        err.diagnostics
    );

    let box_page = "<link rel=\"insular-import\" href=\"./box-wrapper.html\">\n<box-wrapper :island=\"box\"></box-wrapper>";
    let template = analyze(box_page, &dir.join("box-page.html")).unwrap();
    assert_eq!(template.roots.len(), 2);

    let _ = std::fs::remove_dir_all(&dir);
}
