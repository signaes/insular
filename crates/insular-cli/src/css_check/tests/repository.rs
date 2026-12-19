//! End-to-end repository fixture tests and output modes.

#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::*;

#[test]
fn repository_passes_for_valid_fixture() {
    let root = temp_root("valid");
    write_valid_repo(&root);
    let result = check_repository(&root).unwrap();
    assert!(result.ok);
    assert_eq!(result.stylesheets, 6);
    assert!(!result.passed.is_empty());
    assert_eq!(emit_result(result, Output::Text), ExitCode::SUCCESS);
    assert_eq!(run(&root, Output::Json), ExitCode::SUCCESS);
    let _ = fs::remove_dir_all(&root);
}

#[test]
fn missing_token_file_and_gallery_style_errors_are_reported() {
    let root = temp_root("missing");
    write_valid_repo(&root);
    fs::remove_file(root.join("examples/gallery/themes/default.css")).unwrap();
    let err = check_repository(&root).unwrap_err();
    assert!(err.to_string().contains("cannot read"));

    let root = temp_root("missing-gallery");
    write_valid_repo(&root);
    fs::remove_file(root.join("crates/insular-cli/src/gallery/styles.rs")).unwrap();
    let err = check_repository(&root).unwrap_err();
    assert!(err.to_string().contains("cannot read"));

    let root = temp_root("missing-dark");
    write_valid_repo(&root);
    fs::remove_file(root.join("examples/gallery/themes/dark.css")).unwrap();
    let err = check_repository(&root).unwrap_err();
    assert!(err.to_string().contains("cannot read"));
}

#[test]
fn token_file_without_properties_fails_and_skips_rest() {
    let root = temp_root("no-props");
    write_valid_repo(&root);
    write(
        &root.join("examples/gallery/themes/default.css"),
        ".x { color: red; }",
    );
    let result = check_repository(&root).unwrap();
    assert!(!result.ok);
    assert!(diagnostics_for(&result).contains(&"no custom properties found".to_string()));
}

#[test]
fn gallery_css_failures_cover_extraction_and_rules() {
    let root = temp_root("gallery");
    write_valid_repo(&root);
    write(
        &root.join("crates/insular-cli/src/gallery/styles.rs"),
        "const OTHER: &str = \"x\";",
    );
    let result = check_repository(&root).unwrap();
    assert!(
        diagnostics_for(&result)
            .iter()
            .any(|message| message.contains("could not extract GALLERY_CSS raw string"))
    );

    write(
        &root.join("crates/insular-cli/src/gallery/styles.rs"),
        "const GALLERY_CSS: &str = r#\"\n.a { color: var(--missing); }\n\"#;\n",
    );
    let result = check_repository(&root).unwrap();
    let messages = diagnostics_for(&result);
    assert!(
        messages
            .iter()
            .any(|m| m.contains("no custom properties found"))
    );

    write(
        &root.join("crates/insular-cli/src/gallery/styles.rs"),
        "const GALLERY_CSS: &str = r#\"\n:root { --x: oklch(1 0 0); }\n.a { color: var(--missing); }\n\"#;\n",
    );
    let result = check_repository(&root).unwrap();
    let messages = diagnostics_for(&result);
    assert!(
        messages
            .iter()
            .any(|m| m.contains("undefined token reference --missing"))
    );
    assert!(
        messages
            .iter()
            .any(|m| m == "missing prefers-reduced-motion guard")
    );
    assert!(messages.iter().any(|m| m == "missing @page rule"));
    assert!(messages.iter().any(|m| m == "missing @media print rule"));
}

#[test]
fn project_failures_cover_imports_tokens_and_dark_theme_rules() {
    let root = temp_root("rules");
    write_valid_repo(&root);
    write(
        &root.join("examples/gallery/components/button/button.css"),
        ".button { color: var(--missing); }\n",
    );
    let result = check_repository(&root).unwrap();
    let messages = diagnostics_for(&result);
    assert!(
        messages
            .iter()
            .any(|m| m.contains("gallery component CSS must import"))
    );
    assert!(
        messages
            .iter()
            .any(|m| m.contains("undefined token reference --missing"))
    );
    assert!(
        messages
            .iter()
            .any(|m| m.contains("@import must be the first rule"))
    );

    write(
        &root.join("examples/gallery/components/button/button.css"),
        ".button { color: var(--color-text); }\n@import url(\"../../themes/other.css\");\n",
    );
    let result = check_repository(&root).unwrap();
    let messages = diagnostics_for(&result);
    assert!(messages.iter().any(|m| m.contains("does not resolve to")));
    assert!(
        messages
            .iter()
            .any(|m| m.contains("@import must be the first rule"))
    );

    write(
        &root.join("examples/gallery/themes/dark.css"),
        "x { color: red; }\n:root { --color-text: oklch(1 0 0); --unknown: var(--x); }\n",
    );
    let result = check_repository(&root).unwrap();
    let messages = diagnostics_for(&result);
    assert!(
        messages
            .iter()
            .any(|m| m.contains("dark theme must only swap"))
    );
    assert!(
        messages
            .iter()
            .any(|m| m.contains("dark theme must reference palette tokens"))
    );
    assert!(
        messages
            .iter()
            .any(|m| m.contains("must be a token reference"))
    );
    assert!(
        messages
            .iter()
            .any(|m| m.contains("overrides undefined token --unknown"))
    );
    assert!(messages.iter().any(|m| m.contains("missing dark override")));
    assert!(
        messages
            .iter()
            .any(|m| m.contains("dark theme must restore light tokens for print"))
    );

    write(
        &root.join("examples/site/static/style.css"),
        ":root { --color-text: oklch(20% 0 0); --color-bg: oklch(100% 0 0); }\n",
    );
    let result = check_repository(&root).unwrap();
    let messages = diagnostics_for(&result);
    assert!(
        messages
            .iter()
            .any(|m| m.contains("missing prefers-reduced-motion"))
    );
    assert!(messages.iter().any(|m| m == "missing @page rule"));
    assert!(messages.iter().any(|m| m == "missing @media print rule"));
}
