use super::*;

#[test]
fn errors_when_target_directory_already_exists() {
    let source_dir = temp_dir();
    let components_dir = temp_dir();

    source_with_version_manifest(&source_dir);
    write_file_helper(&source_dir, "button.html", "");
    std::fs::create_dir_all(components_dir.join("button")).unwrap();

    let err = clone_component(
        &format!("{}/v1.0.0", source_dir.display()),
        &components_dir,
        None,
        false,
        Output::Text,
    )
    .unwrap_err();

    assert!(err.to_string().contains("already exists"));
}

#[test]
fn clones_component_with_as_name() {
    let source_dir = temp_dir();
    let components_dir = temp_dir();

    source_with_version_manifest(&source_dir);
    write_file_helper(&source_dir, "button.html", "<button>Click me</button>");
    write_file_helper(&source_dir, "button.css", "button { color: red; }");
    write_file_helper(&source_dir, "button.ts", "export function init() {}");

    clone_component(
        &format!("{}/v1.0.0", source_dir.display()),
        &components_dir,
        Some("shadcn-button"),
        false,
        Output::Text,
    )
    .unwrap();

    assert!(components_dir.join("shadcn-button").is_dir());
    assert!(!components_dir.join("button").exists());
    assert_eq!(
        std::fs::read_to_string(components_dir.join("shadcn-button/shadcn-button.html")).unwrap(),
        "<button>Click me</button>"
    );
    assert_eq!(
        std::fs::read_to_string(components_dir.join("shadcn-button/shadcn-button.css")).unwrap(),
        "button { color: red; }"
    );
    assert_eq!(
        std::fs::read_to_string(components_dir.join("shadcn-button/shadcn-button.ts")).unwrap(),
        "export function init() {}"
    );
}

#[test]
fn clones_tsx_component_with_as_name() {
    let source_dir = temp_dir();
    let components_dir = temp_dir();
    let tsx = "import { defineComponent, state } from \"@insular/runtime\";\nexport default defineComponent({ name: \"button\", transitions: {}, render: () => <button>Hi</button> });\n";

    source_with_version_manifest(&source_dir);
    write_file_helper(&source_dir, "button.tsx", tsx);

    clone_component(
        &format!("{}/v1.0.0", source_dir.display()),
        &components_dir,
        Some("shadcn-button"),
        false,
        Output::Text,
    )
    .unwrap();

    assert_eq!(
        std::fs::read_to_string(components_dir.join("shadcn-button/shadcn-button.tsx")).unwrap(),
        tsx
    );
    assert!(!components_dir.join("button").exists());
}

#[test]
fn clone_as_rejects_invalid_name() {
    let source_dir = temp_dir();
    let components_dir = temp_dir();

    source_with_version_manifest(&source_dir);
    write_file_helper(&source_dir, "button.html", "");

    let err = clone_component(
        &format!("{}/v1.0.0", source_dir.display()),
        &components_dir,
        Some("button/collides"),
        false,
        Output::Text,
    )
    .unwrap_err();

    assert!(err.to_string().contains("invalid `--as` name"));
}
