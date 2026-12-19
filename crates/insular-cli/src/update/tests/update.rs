use super::*;

#[test]
fn updates_component_to_new_default_version() {
    let registry = temp_dir();
    let components_dir = temp_dir();

    add_button(&components_dir, &registry, "1.0.0");
    package_component(&registry, "2.0.0");

    update_one(
        "button",
        &components_dir,
        None,
        &options(false, true, false),
        Kind::Update,
        Output::Text,
    )
    .unwrap();

    assert!(
        components_dir
            .join("button/dist/v2.0.0/button.html")
            .is_file()
    );
    assert!(
        components_dir
            .join("button/dist/v1.0.0/button.html")
            .is_file()
    );

    let manifest = std::fs::read_to_string(components_dir.join("button/manifest.json")).unwrap();
    assert!(manifest.contains(r#""version":"#));
    assert!(manifest.contains("2.0.0"));

    let lock = LockFile::load(&LockFile::path_in(&components_dir)).unwrap();
    assert!(lock.components.contains_key("button@2.0.0"));
    assert!(!lock.components.contains_key("button@1.0.0"));
}

#[test]
fn updates_component_to_explicit_version() {
    let registry = temp_dir();
    let components_dir = temp_dir();

    add_button(&components_dir, &registry, "1.0.0");
    package_component(&registry, "2.0.0");

    update_one(
        "button",
        &components_dir,
        Some("2.0.0"),
        &options(false, true, false),
        Kind::Update,
        Output::Text,
    )
    .unwrap();

    let lock = LockFile::load(&LockFile::path_in(&components_dir)).unwrap();
    assert!(lock.components.contains_key("button@2.0.0"));
}

#[test]
fn skips_when_already_up_to_date() {
    let registry = temp_dir();
    let components_dir = temp_dir();

    add_button(&components_dir, &registry, "1.0.0");

    update_one(
        "button",
        &components_dir,
        None,
        &options(false, true, false),
        Kind::Update,
        Output::Text,
    )
    .unwrap();

    let lock = LockFile::load(&LockFile::path_in(&components_dir)).unwrap();
    assert!(lock.components.contains_key("button@1.0.0"));
    assert_eq!(lock.components.len(), 1);
}

#[test]
fn detects_local_modifications() {
    let registry = temp_dir();
    let components_dir = temp_dir();

    add_button(&components_dir, &registry, "1.0.0");
    package_component(&registry, "2.0.0");

    std::fs::write(
        components_dir.join("button/dist/v1.0.0/button.html"),
        "<button>modified</button>",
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

    assert!(err.to_string().contains("local modifications"));
}
