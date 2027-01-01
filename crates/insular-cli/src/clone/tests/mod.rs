#![allow(clippy::unwrap_used, clippy::expect_used)] // Tests fail fast by panicking; production paths deny both lints.

use super::*;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn temp_dir() -> PathBuf {
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("insular_clone_{n}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write_file_helper(dir: &Path, name: &str, content: &str) {
    let path = dir.join(name);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    std::fs::write(path, content).unwrap();
}

fn source_with_version_manifest(source_dir: &Path) {
    write_file_helper(
        source_dir,
        "dist/v1.0.0/manifest.json",
        r#"{"name":"button","version":"1.0.0","hash":"sha256:0000000000000000000000000000000000000000000000000000000000000000","files":{}}"#,
    );
}

#[test]
fn clones_component_from_local_path() {
    let source_dir = temp_dir();
    let components_dir = temp_dir();

    source_with_version_manifest(&source_dir);
    write_file_helper(&source_dir, "button.html", "<button>Click me</button>");
    write_file_helper(&source_dir, "button.css", "button { color: red; }");
    write_file_helper(&source_dir, "button.ts", "export function init() {}");

    clone_component(
        &format!("{}/v1.0.0", source_dir.display()),
        &components_dir,
        None,
        false,
        Output::Text,
    )
    .unwrap();

    assert!(components_dir.join("button").is_dir());
    assert_eq!(
        std::fs::read_to_string(components_dir.join("button/button.html")).unwrap(),
        "<button>Click me</button>"
    );
    assert_eq!(
        std::fs::read_to_string(components_dir.join("button/button.css")).unwrap(),
        "button { color: red; }"
    );
    assert_eq!(
        std::fs::read_to_string(components_dir.join("button/button.ts")).unwrap(),
        "export function init() {}"
    );
    assert!(!components_dir.join("button/manifest.json").exists());
    assert!(!components_dir.join("button/insular.lock.json").exists());
}

#[test]
fn clones_tsx_component_from_local_path() {
    let source_dir = temp_dir();
    let components_dir = temp_dir();
    let tsx = "import { defineComponent, state } from \"@insular/runtime\";\nexport default defineComponent({ name: \"button\", transitions: {}, render: () => <button>Hi</button> });\n";

    source_with_version_manifest(&source_dir);
    write_file_helper(&source_dir, "button.tsx", tsx);
    write_file_helper(&source_dir, "button.css", "button { color: red; }");

    clone_component(
        &format!("{}/v1.0.0", source_dir.display()),
        &components_dir,
        None,
        false,
        Output::Text,
    )
    .unwrap();

    assert_eq!(
        std::fs::read_to_string(components_dir.join("button/button.tsx")).unwrap(),
        tsx
    );
    assert!(components_dir.join("button/button.css").is_file());
    assert!(!components_dir.join("button/button.html").exists());
    assert!(!components_dir.join("button/manifest.json").exists());
}

#[test]
fn clones_tsx_component_from_url() {
    use crate::add::tests::coverage::{http_response, serve};

    let tsx = "import { defineComponent, state } from \"@insular/runtime\";\nexport default defineComponent({ name: \"button\", transitions: {}, render: () => <button>Hi</button> });\n";
    let manifest = r#"{"name":"button","version":"1.0.0","hash":"h","files":{"button.tsx":"h"}}"#;
    let (base, _handle) = serve(vec![
        http_response("200 OK", manifest),
        http_response("404 Not Found", ""),
        http_response("404 Not Found", ""),
        http_response("200 OK", tsx),
        http_response("404 Not Found", ""),
        http_response("404 Not Found", ""),
        http_response("404 Not Found", ""),
        http_response("404 Not Found", ""),
    ]);
    let components_dir = temp_dir();

    clone_component(
        &format!("{base}/components/button/v1.0.0"),
        &components_dir,
        None,
        false,
        Output::Text,
    )
    .unwrap();

    assert_eq!(
        std::fs::read_to_string(components_dir.join("button/button.tsx")).unwrap(),
        tsx
    );
    assert!(!components_dir.join("button/button.html").exists());
}

#[test]
fn prefers_ts_over_js_and_warns() {
    let source_dir = temp_dir();
    let components_dir = temp_dir();

    source_with_version_manifest(&source_dir);
    write_file_helper(&source_dir, "button.html", "");
    write_file_helper(&source_dir, "button.ts", "export const ts = true;");
    write_file_helper(&source_dir, "button.js", "export const js = true;");

    clone_component(
        &format!("{}/v1.0.0", source_dir.display()),
        &components_dir,
        None,
        false,
        Output::Text,
    )
    .unwrap();

    assert!(components_dir.join("button/button.ts").is_file());
    assert!(!components_dir.join("button/button.js").exists());
    assert_eq!(
        std::fs::read_to_string(components_dir.join("button/button.ts")).unwrap(),
        "export const ts = true;"
    );
}

#[test]
fn falls_back_to_js_when_ts_is_missing() {
    let source_dir = temp_dir();
    let components_dir = temp_dir();

    source_with_version_manifest(&source_dir);
    write_file_helper(&source_dir, "button.html", "");
    write_file_helper(&source_dir, "button.js", "export const js = true;");

    clone_component(
        &format!("{}/v1.0.0", source_dir.display()),
        &components_dir,
        None,
        false,
        Output::Text,
    )
    .unwrap();

    assert!(components_dir.join("button/button.js").is_file());
    assert!(!components_dir.join("button/button.ts").exists());
}

mod as_name;

#[test]
fn run_reports_success_and_failure() {
    let source_dir = temp_dir();
    let components_dir = temp_dir();
    source_with_version_manifest(&source_dir);
    write_file_helper(&source_dir, "button.html", "<button>Hi</button>");

    let source = format!("{}/v1.0.0", source_dir.display());
    assert_eq!(
        run(&source, &components_dir, None, false, Output::Text),
        ExitCode::SUCCESS
    );
    assert_eq!(
        run(&source, &components_dir, None, false, Output::Json),
        ExitCode::FAILURE
    );
    assert_eq!(
        run("missing-source", &components_dir, None, false, Output::Text),
        ExitCode::FAILURE
    );
}

#[test]
fn dry_run_and_json_mode_cover_all_file_combinations() {
    let source_dir = temp_dir();
    let components_dir = temp_dir();
    source_with_version_manifest(&source_dir);
    write_file_helper(&source_dir, "button.html", "");
    write_file_helper(&source_dir, "button.ts", "export const x = 1;");
    write_file_helper(&source_dir, "button.js", "export const x = 1;");
    let source = format!("{}/v1.0.0", source_dir.display());

    clone_component(&source, &components_dir, None, true, Output::Text).unwrap();
    assert!(!components_dir.join("button").exists());

    clone_component(&source, &components_dir, None, false, Output::Json).unwrap();
    assert!(components_dir.join("button/button.ts").is_file());

    let empty_source = temp_dir();
    let empty_components = temp_dir();
    source_with_version_manifest(&empty_source);
    clone_component(
        &format!("{}/v1.0.0", empty_source.display()),
        &empty_components,
        None,
        false,
        Output::Text,
    )
    .unwrap();
    assert!(empty_components.join("button").is_dir());
    assert_eq!(
        std::fs::read_dir(empty_components.join("button"))
            .unwrap()
            .count(),
        0
    );
}

#[test]
fn reports_create_and_write_errors() {
    let source_dir = temp_dir();
    source_with_version_manifest(&source_dir);
    write_file_helper(&source_dir, "button.html", "");
    let source = format!("{}/v1.0.0", source_dir.display());

    let bad_source = temp_dir();
    source_with_version_manifest(&bad_source);
    std::fs::create_dir_all(bad_source.join("button.html")).unwrap();
    let err = clone_component(
        &format!("{}/v1.0.0", bad_source.display()),
        &temp_dir(),
        None,
        false,
        Output::Text,
    )
    .unwrap_err();
    assert!(err.to_string().contains("cannot read"));

    let base = temp_dir();
    let blocker = base.join("blocker");
    write_file_helper(&base, "blocker", "x");
    let err = clone_component(&source, &blocker, None, false, Output::Text).unwrap_err();
    assert!(err.to_string().contains("cannot create"));

    let target = temp_dir();
    std::fs::create_dir_all(target.join("button.html")).unwrap();
    let err = crate::clone::files::write_file(&target, "button.html", b"x").unwrap_err();
    assert!(err.to_string().contains("cannot write"));
}

#[test]
fn clones_root_directory_sidecar_to_types_ts_and_normalizes_flat_name() {
    let source_dir = temp_dir();
    let components_dir = temp_dir();
    source_with_version_manifest(&source_dir);
    write_file_helper(&source_dir, "button.html", "<button>Hi</button>");
    write_file_helper(
        &source_dir,
        "types.ts",
        "export type Props = { label: string };\n",
    );
    clone_component(
        &format!("{}/v1.0.0", source_dir.display()),
        &components_dir,
        None,
        false,
        Output::Text,
    )
    .unwrap();
    assert_eq!(
        std::fs::read_to_string(components_dir.join("button/types.ts")).unwrap(),
        "export type Props = { label: string };\n"
    );

    let flat_dir = temp_dir();
    let flat_components = temp_dir();
    source_with_version_manifest(&flat_dir);
    write_file_helper(&flat_dir, "button.html", "<button>Hi</button>");
    write_file_helper(
        &flat_dir,
        "button.types.ts",
        "export type Props = { label: string };\n",
    );
    clone_component(
        &format!("{}/v1.0.0", flat_dir.display()),
        &flat_components,
        Some("forked"),
        false,
        Output::Text,
    )
    .unwrap();
    assert_eq!(
        std::fs::read_to_string(flat_components.join("forked/types.ts")).unwrap(),
        "export type Props = { label: string };\n"
    );
    assert!(!flat_components.join("forked/forked.types.ts").exists());
    let _ = std::fs::remove_dir_all(&source_dir);
    let _ = std::fs::remove_dir_all(&components_dir);
    let _ = std::fs::remove_dir_all(&flat_dir);
    let _ = std::fs::remove_dir_all(&flat_components);
}

#[test]
fn dry_run_fetches_sidecar_without_writing() {
    let source_dir = temp_dir();
    let components_dir = temp_dir();
    source_with_version_manifest(&source_dir);
    write_file_helper(&source_dir, "button.html", "");
    write_file_helper(
        &source_dir,
        "types.ts",
        "export type Props = { label: string };\n",
    );
    clone_component(
        &format!("{}/v1.0.0", source_dir.display()),
        &components_dir,
        None,
        true,
        Output::Text,
    )
    .unwrap();
    assert!(!components_dir.join("button").exists());
    let _ = std::fs::remove_dir_all(&source_dir);
    let _ = std::fs::remove_dir_all(&components_dir);
}
