use super::*;

#[test]
fn downgrade_to_older_version() {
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

    update_one(
        "button",
        &components_dir,
        Some("1.0.0"),
        &options(false, true, false),
        Kind::Downgrade,
        Output::Text,
    )
    .unwrap();

    let lock = LockFile::load(&LockFile::path_in(&components_dir)).unwrap();
    assert!(lock.components.contains_key("button@1.0.0"));
    assert!(!lock.components.contains_key("button@2.0.0"));
}

#[test]
fn downgrade_rejects_same_version() {
    let registry = temp_dir();
    let components_dir = temp_dir();

    add_button(&components_dir, &registry, "1.0.0");

    let err = update_one(
        "button",
        &components_dir,
        Some("1.0.0"),
        &options(false, true, false),
        Kind::Downgrade,
        Output::Text,
    )
    .unwrap_err();

    assert!(err.to_string().contains("must be lower"));
}

#[test]
fn downgrade_rejects_newer_version() {
    let registry = temp_dir();
    let components_dir = temp_dir();

    add_button(&components_dir, &registry, "1.0.0");
    package_component(&registry, "2.0.0");

    let err = update_one(
        "button",
        &components_dir,
        Some("2.0.0"),
        &options(false, true, false),
        Kind::Downgrade,
        Output::Text,
    )
    .unwrap_err();

    assert!(err.to_string().contains("must be lower"));
}
