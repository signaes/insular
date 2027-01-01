//! Tests for versioned and manifest-backed component imports.

use super::*;

#[test]
fn versioned_component_import_uses_root_file_when_present() {
    let dir = make_temp();
    write_file(
        &dir,
        "button/manifest.json",
        r#"{"name":"button","version":"1.0.0"}"#,
    );
    write_file(&dir, "button/button.html", "<button>dev</button>");
    write_file(
        &dir,
        "button/dist/v1.0.0/button.html",
        "<button>v1</button>",
    );
    write_file(
        &dir,
        "page.html",
        r#"<link rel="insular-import" href="./button"><button></button>"#,
    );

    let template = analyze(
        &std::fs::read_to_string(dir.join("page.html")).unwrap(),
        &dir.join("page.html"),
    )
    .unwrap();

    let Node::Component(call) = &template.roots[0] else {
        panic!("expected component call");
    };
    assert!(call.def.versioned);
    assert_eq!(call.def.path, dir.join("button/button.html"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn versioned_component_import_uses_default_version_when_no_root_file() {
    let dir = make_temp();
    write_file(
        &dir,
        "button/manifest.json",
        r#"{"name":"button","version":"1.0.0"}"#,
    );
    write_file(
        &dir,
        "button/dist/v1.0.0/button.html",
        "<button>v1</button>",
    );
    write_file(
        &dir,
        "page.html",
        r#"<link rel="insular-import" href="./button"><button></button>"#,
    );

    let template = analyze(
        &std::fs::read_to_string(dir.join("page.html")).unwrap(),
        &dir.join("page.html"),
    )
    .unwrap();

    let Node::Component(call) = &template.roots[0] else {
        panic!("expected component call");
    };
    assert!(call.def.versioned);
    assert_eq!(call.def.path, dir.join("button/dist/v1.0.0/button.html"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn versioned_component_import_uses_root_tsx_precompiled_template() {
    let dir = make_temp();
    write_file(
        &dir,
        "button/manifest.json",
        r#"{"name":"button","version":"1.0.0"}"#,
    );
    write_file(&dir, "button/button.tsx", "export default null;");
    write_file(
        &dir,
        "page.html",
        r#"<link rel="insular-import" href="./button"><button></button>"#,
    );
    let mut aliases = Aliases::new();
    aliases = aliases.with_precompiled(dir.join("button/button.tsx"), "<button>dev</button>");

    let template = analyze_with_aliases(
        &std::fs::read_to_string(dir.join("page.html")).unwrap(),
        &dir.join("page.html"),
        &aliases,
    )
    .unwrap();

    let Node::Component(call) = &template.roots[0] else {
        panic!("expected component call");
    };
    assert!(call.def.versioned);
    assert_eq!(call.def.path, dir.join("button/button.tsx"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn versioned_component_import_uses_default_version_tsx() {
    let dir = make_temp();
    write_file(
        &dir,
        "button/manifest.json",
        r#"{"name":"button","version":"1.0.0"}"#,
    );
    write_file(
        &dir,
        "button/dist/v1.0.0/button.tsx",
        "export default null;",
    );
    write_file(
        &dir,
        "page.html",
        r#"<link rel="insular-import" href="./button"><button></button>"#,
    );
    let mut aliases = Aliases::new();
    aliases = aliases.with_precompiled(
        dir.join("button/dist/v1.0.0/button.tsx"),
        "<button>v1</button>",
    );

    let template = analyze_with_aliases(
        &std::fs::read_to_string(dir.join("page.html")).unwrap(),
        &dir.join("page.html"),
        &aliases,
    )
    .unwrap();

    let Node::Component(call) = &template.roots[0] else {
        panic!("expected component call");
    };
    assert!(call.def.versioned);
    assert_eq!(call.def.path, dir.join("button/dist/v1.0.0/button.tsx"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn version_directive_selects_tsx_version() {
    let dir = make_temp();
    write_file(
        &dir,
        "button/manifest.json",
        r#"{"name":"button","version":"1.0.0"}"#,
    );
    write_file(&dir, "button/button.html", "<button>dev</button>");
    write_file(
        &dir,
        "button/dist/v2.0.0/button.tsx",
        "export default null;",
    );
    write_file(
        &dir,
        "page.html",
        r#"<link rel="insular-import" href="./button"><button :version="2.0.0"></button>"#,
    );
    let mut aliases = Aliases::new();
    aliases = aliases.with_precompiled(
        dir.join("button/dist/v2.0.0/button.tsx"),
        "<button>v2</button>",
    );
    aliases = aliases.with_precompiled_state(dir.join("button/dist/v2.0.0/button.tsx"), "idle");

    let template = analyze_with_aliases(
        &std::fs::read_to_string(dir.join("page.html")).unwrap(),
        &dir.join("page.html"),
        &aliases,
    )
    .unwrap();

    let Node::Component(call) = &template.roots[0] else {
        panic!("expected component call");
    };
    assert_eq!(call.def.path, dir.join("button/dist/v2.0.0/button.tsx"));
    assert!(call.def.default_state.is_some());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn version_directive_selects_specific_version() {
    let dir = make_temp();
    write_file(
        &dir,
        "button/manifest.json",
        r#"{"name":"button","version":"1.0.0"}"#,
    );
    write_file(
        &dir,
        "button/dist/v1.0.0/button.html",
        "<button>v1</button>",
    );
    write_file(
        &dir,
        "button/dist/v2.0.0/button.html",
        "<button>v2</button>",
    );
    write_file(
        &dir,
        "page.html",
        r#"<link rel="insular-import" href="./button"><button :version="2.0.0"></button>"#,
    );

    let template = analyze(
        &std::fs::read_to_string(dir.join("page.html")).unwrap(),
        &dir.join("page.html"),
    )
    .unwrap();

    let Node::Component(call) = &template.roots[0] else {
        panic!("expected component call");
    };
    assert_eq!(call.def.path, dir.join("button/dist/v2.0.0/button.html"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn version_directive_on_non_versioned_component_is_an_error() {
    let dir = make_temp();
    write_file(&dir, "button.html", "<button>plain</button>");
    write_file(
        &dir,
        "page.html",
        r#"<link rel="insular-import" href="./button.html"><button :version="2.0.0"></button>"#,
    );

    let err = analyze(
        &std::fs::read_to_string(dir.join("page.html")).unwrap(),
        &dir.join("page.html"),
    )
    .unwrap_err();
    assert!(err.to_string().contains(":version"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn missing_version_directory_is_an_error() {
    let dir = make_temp();
    write_file(
        &dir,
        "button/manifest.json",
        r#"{"name":"button","version":"1.0.0"}"#,
    );
    write_file(&dir, "button/button.html", "<button>dev</button>");
    write_file(
        &dir,
        "page.html",
        r#"<link rel="insular-import" href="./button"><button :version="9.9.9"></button>"#,
    );

    let err = analyze(
        &std::fs::read_to_string(dir.join("page.html")).unwrap(),
        &dir.join("page.html"),
    )
    .unwrap_err();
    assert!(err.to_string().contains("version `9.9.9`"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn version_directive_reuses_cached_version_definition() {
    let dir = make_temp();
    write_file(
        &dir,
        "button/manifest.json",
        r#"{"name":"button","version":"1.0.0"}"#,
    );
    write_file(&dir, "button/button.html", "<button>root</button>");
    write_file(
        &dir,
        "button/dist/v2.0.0/button.html",
        "<button>v2</button>",
    );
    write_file(
        &dir,
        "page.html",
        r#"<link rel="insular-import" href="./button"><button :version="2.0.0"></button><button :version="2.0.0"></button>"#,
    );

    let template = analyze(
        &std::fs::read_to_string(dir.join("page.html")).unwrap(),
        &dir.join("page.html"),
    )
    .unwrap();
    let paths: Vec<_> = template
        .roots
        .iter()
        .filter_map(|node| match node {
            Node::Component(call) => Some(call.def.path.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(paths.len(), 2);
    assert_eq!(paths[0], dir.join("button/dist/v2.0.0/button.html"));
    assert_eq!(paths[1], paths[0]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn versioned_alias_uses_alias_as_tag() {
    let dir = make_temp();
    write_file(
        &dir,
        "button/manifest.json",
        r#"{"name":"button","version":"1.0.0"}"#,
    );
    write_file(&dir, "button/button.html", "<button>root</button>");
    write_file(
        &dir,
        "page.html",
        r#"<link rel="insular-import" href="my-button"><my-button></my-button>"#,
    );

    let mut aliases = Aliases::new();
    aliases.insert("my-button".to_string(), dir.join("button"));
    let template = analyze_with_aliases(
        &std::fs::read_to_string(dir.join("page.html")).unwrap(),
        &dir.join("page.html"),
        &aliases,
    )
    .unwrap();
    assert!(template.imports.contains_key("my-button"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn versioned_import_as_renames_tag() {
    let dir = make_temp();
    write_file(
        &dir,
        "button/manifest.json",
        r#"{"name":"button","version":"1.0.0"}"#,
    );
    write_file(&dir, "button/button.html", "<button>root</button>");
    write_file(
        &dir,
        "page.html",
        r#"<link rel="insular-import" href="./button" as="my-button"><my-button></my-button>"#,
    );

    let template = analyze(
        &std::fs::read_to_string(dir.join("page.html")).unwrap(),
        &dir.join("page.html"),
    )
    .unwrap();
    assert!(template.imports.contains_key("my-button"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn duplicate_versioned_import_is_an_error() {
    let dir = make_temp();
    write_file(
        &dir,
        "button/manifest.json",
        r#"{"name":"button","version":"1.0.0"}"#,
    );
    write_file(&dir, "button/button.html", "<button>root</button>");
    write_file(
        &dir,
        "page.html",
        r#"<link rel="insular-import" href="./button"><link rel="insular-import" href="./button">"#,
    );

    let err = analyze(
        &std::fs::read_to_string(dir.join("page.html")).unwrap(),
        &dir.join("page.html"),
    )
    .unwrap_err();
    assert!(
        err.to_string()
            .contains("duplicate import for tag `button`")
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn versioned_component_without_template_is_an_error() {
    let dir = make_temp();
    write_file(
        &dir,
        "button/manifest.json",
        r#"{"name":"button","version":"1.0.0"}"#,
    );
    write_file(
        &dir,
        "page.html",
        r#"<link rel="insular-import" href="./button">"#,
    );

    let err = analyze(
        &std::fs::read_to_string(dir.join("page.html")).unwrap(),
        &dir.join("page.html"),
    )
    .unwrap_err();
    assert!(err.to_string().contains("has no template"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn cyclic_version_import_is_an_error() {
    let dir = make_temp();
    write_file(
        &dir,
        "button/manifest.json",
        r#"{"name":"button","version":"1.0.0"}"#,
    );
    write_file(&dir, "button/button.html", "<button>root</button>");
    write_file(
        &dir,
        "button/dist/v2.0.0/button.html",
        r#"<link rel="insular-import" href="button"><button :version="2.0.0"></button>"#,
    );
    write_file(
        &dir,
        "page.html",
        r#"<link rel="insular-import" href="button"><button :version="2.0.0"></button>"#,
    );

    let mut aliases = Aliases::new();
    aliases.insert("button".to_string(), dir.join("button"));
    let err = analyze_with_aliases(
        &std::fs::read_to_string(dir.join("page.html")).unwrap(),
        &dir.join("page.html"),
        &aliases,
    )
    .unwrap_err();
    assert!(err.to_string().contains("cyclic import of version `2.0.0`"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn versioned_template_read_and_analysis_errors_propagate() {
    let dir = make_temp();
    write_file(
        &dir,
        "button/manifest.json",
        r#"{"name":"button","version":"1.0.0"}"#,
    );
    write_file(&dir, "button/button.html", "<button>root</button>");
    write_file(
        &dir,
        "page.html",
        r#"<link rel="insular-import" href="./button"><button :version="2.0.0"></button>"#,
    );

    let dist = dir.join("button/dist/v2.0.0");
    std::fs::create_dir_all(&dist).unwrap();
    std::fs::write(dist.join("button.html"), [0xff, 0xfe]).unwrap();
    let err = analyze(
        &std::fs::read_to_string(dir.join("page.html")).unwrap(),
        &dir.join("page.html"),
    )
    .unwrap_err();
    assert!(err.to_string().contains("cannot read version `2.0.0`"));

    write_file(
        &dir,
        "button/dist/v2.0.0/button.html",
        r#"<div :nope="x"></div>"#,
    );
    let err = analyze(
        &std::fs::read_to_string(dir.join("page.html")).unwrap(),
        &dir.join("page.html"),
    )
    .unwrap_err();
    assert!(err.to_string().contains("unknown directive `:nope`"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn manifest_validation_reports_object_and_type_errors() {
    let dir = make_temp();
    write_file(&dir, "button/button.html", "<button></button>");
    write_file(
        &dir,
        "page.html",
        r#"<link rel="insular-import" href="./button"><button></button>"#,
    );
    let cases = [
        ("[]", "manifest must be a JSON object"),
        (r#"{"version":"1.0.0"}"#, "manifest is missing `name`"),
        (
            r#"{"name":1,"version":"1.0.0"}"#,
            "manifest `name` must be a string",
        ),
        (
            r#"{"name":"button","version":1}"#,
            "manifest `version` must be a string",
        ),
    ];

    for (manifest, expected) in cases {
        write_file(&dir, "button/manifest.json", manifest);
        let err = analyze(
            &std::fs::read_to_string(dir.join("page.html")).unwrap(),
            &dir.join("page.html"),
        )
        .unwrap_err();
        assert!(err.to_string().contains(expected), "{manifest}: {err}");
    }

    write_file(&dir, "button/manifest.json", r#"{"name":1,"version":2}"#);
    let err = analyze(
        &std::fs::read_to_string(dir.join("page.html")).unwrap(),
        &dir.join("page.html"),
    )
    .unwrap_err();
    let text = err.to_string();
    assert!(text.contains("`name` must be a string"), "{text}");
    assert!(text.contains("`version` must be a string"), "{text}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn versioned_import_cycle_and_read_error_are_reported() {
    let dir = make_temp();
    write_file(
        &dir,
        "button/manifest.json",
        r#"{"name":"button","version":"1.0.0"}"#,
    );
    write_file(
        &dir,
        "button/button.html",
        r#"<link rel="insular-import" href="."><button></button>"#,
    );
    write_file(
        &dir,
        "page.html",
        r#"<link rel="insular-import" href="./button"><button></button>"#,
    );
    let err = analyze(
        &std::fs::read_to_string(dir.join("page.html")).unwrap(),
        &dir.join("page.html"),
    )
    .unwrap_err();
    assert!(err.to_string().contains("cyclic import `button`"));

    std::fs::write(dir.join("button/button.html"), [0xff, 0xfe]).unwrap();
    let err = analyze(
        &std::fs::read_to_string(dir.join("page.html")).unwrap(),
        &dir.join("page.html"),
    )
    .unwrap_err();
    assert!(err.to_string().contains("cannot read import `button`"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn invalid_manifest_is_an_error() {
    let dir = make_temp();
    write_file(&dir, "button/manifest.json", r#"{"name":"button"}"#);
    write_file(&dir, "button/button.html", "<button>dev</button>");
    write_file(
        &dir,
        "page.html",
        r#"<link rel="insular-import" href="./button"><button></button>"#,
    );

    let err = analyze(
        &std::fs::read_to_string(dir.join("page.html")).unwrap(),
        &dir.join("page.html"),
    )
    .unwrap_err();
    assert!(err.to_string().contains("manifest"));
    let _ = std::fs::remove_dir_all(&dir);
}
