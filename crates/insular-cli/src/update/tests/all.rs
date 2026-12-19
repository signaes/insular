use super::super::all::update_all;
use super::*;

#[test]
fn update_all_plans_and_updates() {
    let registry = temp_dir();
    let components_dir = temp_dir();

    add_button(&components_dir, &registry, "1.0.0");
    package_component(&registry, "2.0.0");

    update_all(
        &components_dir,
        None,
        &options(false, true, false),
        Output::Text,
    )
    .unwrap();

    let lock = LockFile::load(&LockFile::path_in(&components_dir)).unwrap();
    assert!(lock.components.contains_key("button@2.0.0"));
}

#[test]
fn update_preserves_as_name() {
    let registry = temp_dir();
    let components_dir = temp_dir();

    add_button(&components_dir, &registry, "1.0.0");
    package_component(&registry, "2.0.0");

    let lock_path = LockFile::path_in(&components_dir);
    let mut lock = LockFile::load(&lock_path).unwrap();
    let entry = lock.components.get("button@1.0.0").unwrap().clone();
    lock.components.remove("button@1.0.0");
    lock.components.insert(
        "shadcn-button@1.0.0".to_string(),
        crate::lock::LockEntry {
            name: "shadcn-button".to_string(),
            version: "1.0.0".to_string(),
            source: entry.source,
            revision: entry.revision,
            hash: entry.hash,
            dependents: Vec::new(),
        },
    );
    lock.save(&lock_path).unwrap();

    std::fs::rename(
        components_dir.join("button"),
        components_dir.join("shadcn-button"),
    )
    .unwrap();

    update_one(
        "shadcn-button",
        &components_dir,
        Some("2.0.0"),
        &options(false, true, false),
        Kind::Update,
        Output::Text,
    )
    .unwrap();

    let lock = LockFile::load(&lock_path).unwrap();
    assert!(lock.components.contains_key("shadcn-button@2.0.0"));
    assert!(!lock.components.contains_key("shadcn-button@1.0.0"));

    let manifest =
        std::fs::read_to_string(components_dir.join("shadcn-button/manifest.json")).unwrap();
    assert!(manifest.contains("\"name\":\"button\""));
}

#[test]
fn force_overwrites_mismatched_target_version() {
    let registry = temp_dir();
    let components_dir = temp_dir();

    add_button(&components_dir, &registry, "1.0.0");
    package_component(&registry, "2.0.0");

    std::fs::create_dir_all(components_dir.join("button/dist/v2.0.0")).unwrap();
    std::fs::write(
        components_dir.join("button/dist/v2.0.0/button.html"),
        "<button>stale</button>",
    )
    .unwrap();
    let files_hash = hash_of("<button>stale</button>");
    let stale_hash = component_hash(&[("button.html".to_string(), files_hash.clone())]);
    std::fs::write(
            components_dir.join("button/dist/v2.0.0/manifest.json"),
            format!(
                r#"{{"name":"button","version":"2.0.0","hash":"{stale_hash}","files":{{"button.html":"{files_hash}"}}}}"#
            ),
        )
        .unwrap();

    let err = update_one(
        "button",
        &components_dir,
        Some("2.0.0"),
        &options(false, true, false),
        Kind::Update,
        Output::Text,
    )
    .unwrap_err();
    assert!(err.to_string().contains("different hash"));

    update_one(
        "button",
        &components_dir,
        Some("2.0.0"),
        &options(true, true, false),
        Kind::Update,
        Output::Text,
    )
    .unwrap();

    let content =
        std::fs::read_to_string(components_dir.join("button/dist/v2.0.0/button.html")).unwrap();
    assert_eq!(content, "<button></button>");
}

#[test]
fn dry_run_does_not_write_files() {
    let registry = temp_dir();
    let components_dir = temp_dir();

    add_button(&components_dir, &registry, "1.0.0");
    package_component(&registry, "2.0.0");

    update_one(
        "button",
        &components_dir,
        None,
        &options(false, true, true),
        Kind::Update,
        Output::Text,
    )
    .unwrap();

    assert!(!components_dir.join("button/dist/v2.0.0").exists());

    let lock = LockFile::load(&LockFile::path_in(&components_dir)).unwrap();
    assert!(lock.components.contains_key("button@1.0.0"));
}
