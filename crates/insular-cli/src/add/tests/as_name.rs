use super::*;

#[test]
fn installs_component_with_as_name() {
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
        Some("shadcn-button"),
        false,
        Output::Text,
    )
    .unwrap();

    assert!(components_dir.join("shadcn-button/manifest.json").is_file());
    assert!(
        components_dir
            .join("shadcn-button/dist/v1.0.0/button.html")
            .is_file()
    );
    assert!(!components_dir.join("button").exists());

    let manifest =
        std::fs::read_to_string(components_dir.join("shadcn-button/manifest.json")).unwrap();
    assert!(manifest.contains("\"name\":\"button\""));

    let lock = LockFile::load(&LockFile::path_in(&components_dir)).unwrap();
    assert!(lock.components.contains_key("shadcn-button@1.0.0"));
}

#[test]
fn add_as_rejects_invalid_name() {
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

    let err = add_component(
        &source_dir.to_string_lossy(),
        &components_dir,
        Some("button/collides"),
        false,
        Output::Text,
    )
    .unwrap_err();

    assert!(err.to_string().contains("invalid `--as` name"));
}

#[test]
fn add_as_rejects_existing_local_directory() {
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
    std::fs::create_dir_all(components_dir.join("shadcn-button")).unwrap();
    write_file(&components_dir.join("shadcn-button"), "manifest.json", "{}");

    let err = add_component(
        &source_dir.to_string_lossy(),
        &components_dir,
        Some("shadcn-button"),
        false,
        Output::Text,
    )
    .unwrap_err();

    assert!(err.to_string().contains("already exists locally"));
}
