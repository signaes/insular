use super::*;

#[test]
fn resolves_transitive_dependency() {
    let registry = temp_dir();
    let components_dir = temp_dir();

    let icon_files_hash = hash_of("<i></i>");
    let icon_component_hash = compute_component_hash(&BTreeMap::from([(
        "icon.html".to_string(),
        icon_files_hash.clone(),
    )]));
    write_file(
        &registry,
        "icon/manifest.json",
        r#"{"name":"icon","version":"1.0.0"}"#,
    );
    write_file(
        &registry,
        "icon/dist/v1.0.0/manifest.json",
        &format!(
            r#"{{"name":"icon","version":"1.0.0","hash":"{icon_component_hash}","files":{{"icon.html":"{icon_files_hash}"}}}}"#
        ),
    );
    write_file(&registry, "icon/dist/v1.0.0/icon.html", "<i></i>");

    let button_files_hash = hash_of("<button></button>");
    let button_component_hash = compute_component_hash(&BTreeMap::from([(
        "button.html".to_string(),
        button_files_hash.clone(),
    )]));
    write_file(
        &registry,
        "button/manifest.json",
        &format!(
            r#"{{"name":"button","version":"1.0.0","dependencies":["{icon_url}"]}}"#,
            icon_url = registry.join("icon").to_string_lossy()
        ),
    );
    write_file(
        &registry,
        "button/dist/v1.0.0/manifest.json",
        &format!(
            r#"{{"name":"button","version":"1.0.0","hash":"{button_component_hash}","files":{{"button.html":"{button_files_hash}"}},"dependencies":["{icon_url}"]}}"#,
            icon_url = registry.join("icon").to_string_lossy()
        ),
    );
    write_file(
        &registry,
        "button/dist/v1.0.0/button.html",
        "<button></button>",
    );

    add_component(
        &registry.join("button").to_string_lossy(),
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
    assert!(components_dir.join("icon/dist/v1.0.0/icon.html").is_file());

    let lock = LockFile::load(&components_dir.join("insular.lock.json")).unwrap();
    assert!(lock.components.contains_key("button@1.0.0"));
    assert!(lock.components.contains_key("icon@1.0.0"));
    assert_eq!(
        lock.graph.get("button@1.0.0"),
        Some(&vec!["icon@1.0.0".to_string()])
    );
}

#[test]
fn detects_circular_dependency() {
    let registry = temp_dir();
    let components_dir = temp_dir();

    let hash_a = compute_component_hash(&BTreeMap::from([("a.html".to_string(), hash_of("a"))]));
    let hash_b = compute_component_hash(&BTreeMap::from([("b.html".to_string(), hash_of("b"))]));

    let a_url = registry.join("a").to_string_lossy().to_string();
    let b_url = registry.join("b").to_string_lossy().to_string();

    write_file(
        &registry,
        "a/manifest.json",
        &format!(r#"{{"name":"a","version":"1.0.0","dependencies":["{b_url}"]}}"#),
    );
    write_file(
        &registry,
        "a/dist/v1.0.0/manifest.json",
        &format!(
            r#"{{"name":"a","version":"1.0.0","hash":"{hash_a}","files":{{"a.html":"{}"}},"dependencies":["{b_url}"]}}"#,
            hash_of("a")
        ),
    );
    write_file(&registry, "a/dist/v1.0.0/a.html", "a");

    write_file(
        &registry,
        "b/manifest.json",
        &format!(r#"{{"name":"b","version":"1.0.0","dependencies":["{a_url}"]}}"#),
    );
    write_file(
        &registry,
        "b/dist/v1.0.0/manifest.json",
        &format!(
            r#"{{"name":"b","version":"1.0.0","hash":"{hash_b}","files":{{"b.html":"{}"}},"dependencies":["{a_url}"]}}"#,
            hash_of("b")
        ),
    );
    write_file(&registry, "b/dist/v1.0.0/b.html", "b");

    let err = add_component(&a_url, &components_dir, None, false, Output::Text).unwrap_err();
    assert!(err.to_string().contains("circular dependency"));
}
