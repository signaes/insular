use super::*;

#[test]
fn island_creates_island_module() {
    let dir = temp_dir();
    generate_component(
        "my-card",
        &dir,
        GenerateOptions {
            island: true,
            ..GenerateOptions::default()
        },
        Output::Text,
    )
    .unwrap();

    let js = std::fs::read_to_string(dir.join("my-card/my-card.js")).unwrap();
    assert!(js.contains("init: () => [{}, { tag: 'none' }]"));
}

#[test]
fn rejects_html_element_name() {
    let dir = temp_dir();
    let err =
        generate_component("button", &dir, GenerateOptions::default(), Output::Text).unwrap_err();
    assert!(err.to_string().contains("standard HTML element"));
}

#[test]
fn rejects_reserved_name() {
    let dir = temp_dir();
    let err =
        generate_component("slot", &dir, GenerateOptions::default(), Output::Text).unwrap_err();
    assert!(err.to_string().contains("reserved"));
}

#[test]
fn rejects_existing_file() {
    let dir = temp_dir();
    std::fs::create_dir_all(dir.join("my-card")).unwrap();
    std::fs::write(dir.join("my-card/my-card.html"), "existing").unwrap();

    let err =
        generate_component("my-card", &dir, GenerateOptions::default(), Output::Text).unwrap_err();
    assert!(err.to_string().contains("already exists"));
}

#[test]
fn generated_css_uses_token_convention() {
    let dir = temp_dir();
    generate_component("my-card", &dir, GenerateOptions::default(), Output::Text).unwrap();

    let css = std::fs::read_to_string(dir.join("my-card/my-card.css")).unwrap();
    assert!(css.contains("--my-card-color"));
    assert!(css.contains("var(--color-text-primary)"));
    assert!(css.contains("--my-card-bg"));
    assert!(css.contains("var(--color-surface-primary)"));
    assert!(css.contains("--my-card-border-color"));
    assert!(css.contains("var(--color-border)"));
}

#[test]
fn generates_typescript_component() {
    let dir = temp_dir();
    generate_component(
        "my-card",
        &dir,
        GenerateOptions {
            ts: true,
            ..GenerateOptions::default()
        },
        Output::Text,
    )
    .unwrap();

    assert!(dir.join("my-card/my-card.html").is_file());
    assert!(dir.join("my-card/my-card.ts").is_file());
    assert!(!dir.join("my-card/my-card.js").exists());
}

#[test]
fn generates_typescript_island_component() {
    let dir = temp_dir();
    generate_component(
        "my-card",
        &dir,
        GenerateOptions {
            island: true,
            ts: true,
            ..GenerateOptions::default()
        },
        Output::Text,
    )
    .unwrap();

    let ts = std::fs::read_to_string(dir.join("my-card/my-card.ts")).unwrap();
    assert!(ts.contains("Record<string, unknown>"));
}

#[test]
fn rejects_ts_with_no_js() {
    let dir = temp_dir();
    let err = generate_component(
        "my-card",
        &dir,
        GenerateOptions {
            no_js: true,
            ts: true,
            ..GenerateOptions::default()
        },
        Output::Text,
    )
    .unwrap_err();
    assert!(err.to_string().contains("--ts cannot be used with --no-js"));
}

#[test]
fn dry_run_does_not_create_files() {
    let dir = temp_dir();
    generate_component(
        "my-card",
        &dir,
        GenerateOptions {
            dry_run: true,
            ..GenerateOptions::default()
        },
        Output::Text,
    )
    .unwrap();

    assert!(!dir.join("my-card").exists());
    assert!(!dir.join("my-card.html").exists());
}

#[test]
fn rejects_island_with_no_js() {
    let dir = temp_dir();
    let err = generate_component(
        "my-card",
        &dir,
        GenerateOptions {
            island: true,
            no_js: true,
            ..GenerateOptions::default()
        },
        Output::Text,
    )
    .unwrap_err();
    assert!(
        err.to_string()
            .contains("--island cannot be used with --no-js")
    );
}

#[test]
fn run_reports_success_and_failure() {
    let dir = temp_dir();
    assert_eq!(
        run("my-card", &dir, GenerateOptions::default(), Output::Text),
        std::process::ExitCode::SUCCESS
    );
    assert_eq!(
        run("button", &dir, GenerateOptions::default(), Output::Json),
        std::process::ExitCode::FAILURE
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn ensure_parent_accepts_path_without_parent() {
    crate::generate::files::ensure_parent(std::path::Path::new("")).unwrap();
}

#[test]
fn reports_parent_creation_and_write_errors() {
    let dir = temp_dir();
    std::fs::create_dir_all(&dir).unwrap();
    let blocker = dir.join("blocker");
    std::fs::write(&blocker, "x").unwrap();
    let err = generate_component(
        "my-card",
        &blocker,
        GenerateOptions::default(),
        Output::Text,
    )
    .unwrap_err();
    assert!(err.to_string().contains("cannot create"));

    let readonly = dir.join("readonly");
    std::fs::create_dir_all(readonly.join("my-card/tests")).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut permissions = std::fs::metadata(readonly.join("my-card"))
            .unwrap()
            .permissions();
        permissions.set_mode(0o555);
        std::fs::set_permissions(readonly.join("my-card"), permissions).unwrap();
    }
    let err = generate_component(
        "my-card",
        &readonly,
        GenerateOptions::default(),
        Output::Text,
    )
    .unwrap_err();
    assert!(err.to_string().contains("cannot write"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut permissions = std::fs::metadata(readonly.join("my-card"))
            .unwrap()
            .permissions();
        permissions.set_mode(0o755);
        std::fs::set_permissions(readonly.join("my-card"), permissions).unwrap();
    }
    let _ = std::fs::remove_dir_all(&dir);
}
