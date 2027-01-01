use super::*;

#[test]
fn adds_component_from_local_path() {
    let source_dir = temp_dir();
    let components_dir = temp_dir();

    let files_hash = hash_of("");
    let component_hash = compute_component_hash(&BTreeMap::from([(
        "button.html".to_string(),
        files_hash.clone(),
    )]));

    write_file(
        &source_dir,
        "manifest.json",
        r#"{"name":"button","version":"1.0.0"}"#,
    );
    write_file(
        &source_dir,
        "dist/v1.0.0/manifest.json",
        &format!(
            r#"{{"name":"button","version":"1.0.0","hash":"{component_hash}","files":{{"button.html":"{files_hash}"}}}}"#
        ),
    );
    write_file(&source_dir, "dist/v1.0.0/button.html", "");

    add_component(
        &source_dir.to_string_lossy(),
        &components_dir,
        None,
        false,
        Output::Text,
    )
    .unwrap();

    assert!(components_dir.join("button/manifest.json").is_file());
    assert!(
        components_dir
            .join("button/dist/v1.0.0/button.html")
            .is_file()
    );
    assert!(
        components_dir
            .join("button/dist/v1.0.0/manifest.json")
            .is_file()
    );
    assert!(components_dir.join("insular.lock.json").is_file());
}

#[test]
fn rejects_manifest_file_name_traversal() {
    let source_dir = temp_dir();
    let components_dir = temp_dir();
    write_file(
        &source_dir,
        "manifest.json",
        r#"{"name":"button","version":"1.0.0"}"#,
    );
    write_file(
        &source_dir,
        "dist/v1.0.0/manifest.json",
        r#"{"name":"button","version":"1.0.0","hash":"h","files":{"../escaped.html":"0000000000000000000000000000000000000000000000000000000000000000"}}"#,
    );

    let err = add_component(
        &source_dir.to_string_lossy(),
        &components_dir,
        None,
        false,
        Output::Text,
    )
    .unwrap_err();
    assert!(err.to_string().contains("must be a relative path"));
    assert!(!components_dir.join("button").exists());
    assert!(!components_dir.join("escaped.html").exists());
    let _ = std::fs::remove_dir_all(&source_dir);
    let _ = std::fs::remove_dir_all(&components_dir);
}

#[test]
fn skips_when_local_hash_matches() {
    let source_dir = temp_dir();
    let components_dir = temp_dir();

    let files_hash = hash_of("");
    let component_hash = compute_component_hash(&BTreeMap::from([(
        "button.html".to_string(),
        files_hash.clone(),
    )]));

    write_file(
        &source_dir,
        "manifest.json",
        r#"{"name":"button","version":"1.0.0"}"#,
    );
    write_file(
        &source_dir,
        "dist/v1.0.0/manifest.json",
        &format!(
            r#"{{"name":"button","version":"1.0.0","hash":"{component_hash}","files":{{"button.html":"{files_hash}"}}}}"#
        ),
    );
    write_file(&source_dir, "dist/v1.0.0/button.html", "");

    add_component(
        &source_dir.to_string_lossy(),
        &components_dir,
        None,
        false,
        Output::Text,
    )
    .unwrap();
    add_component(
        &source_dir.to_string_lossy(),
        &components_dir,
        None,
        false,
        Output::Text,
    )
    .unwrap();

    assert!(
        components_dir
            .join("button/dist/v1.0.0/button.html")
            .is_file()
    );
}

#[test]
fn errors_when_hash_mismatches() {
    let source_dir = temp_dir();
    let components_dir = temp_dir();

    let component_hash = compute_component_hash(&BTreeMap::from([(
        "button.html".to_string(),
        "0000000000000000000000000000000000000000000000000000000000000000".to_string(),
    )]));

    write_file(
        &source_dir,
        "manifest.json",
        r#"{"name":"button","version":"1.0.0"}"#,
    );
    write_file(
        &source_dir,
        "dist/v1.0.0/manifest.json",
        &format!(
            r#"{{"name":"button","version":"1.0.0","hash":"{component_hash}","files":{{"button.html":"0000000000000000000000000000000000000000000000000000000000000000"}}}}"#
        ),
    );
    write_file(&source_dir, "dist/v1.0.0/button.html", "");

    let err = add_component(
        &source_dir.to_string_lossy(),
        &components_dir,
        None,
        false,
        Output::Text,
    )
    .unwrap_err();
    assert!(err.to_string().contains("hash mismatch"));
}

#[test]
fn errors_on_local_name_collision() {
    let source_dir = temp_dir();
    let components_dir = temp_dir();

    write_file(
        &components_dir,
        "button/manifest.json",
        r#"{"name":"button","version":"0.0.1"}"#,
    );

    let files_hash = hash_of("");
    let component_hash = compute_component_hash(&BTreeMap::from([(
        "button.html".to_string(),
        files_hash.clone(),
    )]));

    write_file(
        &source_dir,
        "manifest.json",
        r#"{"name":"button","version":"1.0.0"}"#,
    );
    write_file(
        &source_dir,
        "dist/v1.0.0/manifest.json",
        &format!(
            r#"{{"name":"button","version":"1.0.0","hash":"{component_hash}","files":{{"button.html":"{files_hash}"}}}}"#
        ),
    );
    write_file(&source_dir, "dist/v1.0.0/button.html", "");

    let err = add_component(
        &source_dir.to_string_lossy(),
        &components_dir,
        None,
        false,
        Output::Text,
    )
    .unwrap_err();
    assert!(err.to_string().contains("already exists locally"));
}

#[test]
fn installs_versioned_manifest_with_types_sidecar() {
    let source_dir = temp_dir();
    let components_dir = temp_dir();

    let html_hash = hash_of("<button>Hi</button>");
    let types = "export type Props = { label: string };\n";
    let types_hash = hash_of(types);
    let component_hash = compute_component_hash(&BTreeMap::from([
        ("button.html".to_string(), html_hash.clone()),
        ("types.ts".to_string(), types_hash.clone()),
    ]));

    write_file(
        &source_dir,
        "manifest.json",
        r#"{"name":"button","version":"1.0.0"}"#,
    );
    write_file(
        &source_dir,
        "dist/v1.0.0/manifest.json",
        &format!(
            r#"{{"name":"button","version":"1.0.0","hash":"{component_hash}","files":{{"button.html":"{html_hash}","types.ts":"{types_hash}"}}}}"#
        ),
    );
    write_file(
        &source_dir,
        "dist/v1.0.0/button.html",
        "<button>Hi</button>",
    );
    write_file(&source_dir, "dist/v1.0.0/types.ts", types);

    add_component(
        &source_dir.to_string_lossy(),
        &components_dir,
        None,
        false,
        Output::Text,
    )
    .unwrap();

    assert_eq!(
        std::fs::read_to_string(components_dir.join("button/dist/v1.0.0/types.ts")).unwrap(),
        types
    );
    let lock = LockFile::load(&LockFile::path_in(&components_dir)).unwrap();
    let entry = lock.components.get("button@1.0.0").unwrap();
    assert_eq!(entry.hash, component_hash);
    let _ = std::fs::remove_dir_all(&source_dir);
    let _ = std::fs::remove_dir_all(&components_dir);
}
