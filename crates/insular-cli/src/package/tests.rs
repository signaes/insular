#![allow(clippy::unwrap_used, clippy::expect_used)] // Tests fail fast by panicking; production paths deny both lints.

use super::*;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn temp_dir() -> PathBuf {
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("insular_package_{n}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write_file(dir: &Path, name: &str, content: &str) {
    let path = dir.join(name);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    std::fs::write(path, content).unwrap();
}

#[test]
fn component_hash_matches_pinned_vector() {
    let files = BTreeMap::from([
        ("button.html".to_string(), "abc".to_string()),
        ("button.css".to_string(), "def".to_string()),
    ]);
    assert_eq!(
        hash::compute_component_hash(&files),
        "sha256:83f151d6da7ab26891f988334bd2cbf415e74dfc70849c52ace5dfb5200abb8e"
    );
}

#[test]
fn packages_component_files_into_dist() {
    let dir = temp_dir();
    write_file(
        &dir,
        "manifest.json",
        r#"{"name":"button","version":"1.0.0"}"#,
    );
    write_file(&dir, "button.html", "<button>Hi</button>");
    write_file(&dir, "button.css", "button { color: red; }");

    package_component(&dir, None, false, Output::Text).unwrap();

    assert!(dir.join("dist/v1.0.0/button.html").is_file());
    assert!(dir.join("dist/v1.0.0/button.css").is_file());
    assert!(!dir.join("dist/v1.0.0/button.js").exists());

    let manifest = std::fs::read_to_string(dir.join("dist/v1.0.0/manifest.json")).unwrap();
    assert!(manifest.contains("\"name\":\"button\""));
    assert!(manifest.contains("\"version\":\"1.0.0\""));
    assert!(manifest.contains("\"hash\":"));
    assert!(manifest.contains("\"button.html\""));
    assert!(manifest.contains("\"button.css\""));
}

#[test]
fn packages_tsx_component_source_with_css() {
    let dir = temp_dir();
    let tsx = "import { defineComponent, state } from \"@insular/runtime\";\nexport default defineComponent({ name: \"card\", transitions: {}, render: () => <div /> });\n";
    write_file(
        &dir,
        "manifest.json",
        r#"{"name":"card","version":"1.0.0"}"#,
    );
    write_file(&dir, "card.tsx", tsx);
    write_file(&dir, "card.css", ".card { color: red; }");

    package_component(&dir, None, false, Output::Text).unwrap();

    assert_eq!(
        std::fs::read_to_string(dir.join("dist/v1.0.0/card.tsx")).unwrap(),
        tsx
    );
    assert!(dir.join("dist/v1.0.0/card.css").is_file());
    assert!(!dir.join("dist/v1.0.0/card.js").exists());
    let manifest = std::fs::read_to_string(dir.join("dist/v1.0.0/manifest.json")).unwrap();
    assert!(manifest.contains("\"card.tsx\""), "{manifest}");
    assert!(manifest.contains("\"card.css\""), "{manifest}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn package_requires_at_least_one_file() {
    let dir = temp_dir();
    write_file(
        &dir,
        "manifest.json",
        r#"{"name":"button","version":"1.0.0"}"#,
    );

    let err = package_component(&dir, None, false, Output::Text).unwrap_err();
    assert!(err.to_string().contains("no files to package"));
    assert!(err.to_string().contains("button.tsx"));
}

#[test]
fn bump_packages_new_version_and_updates_manifest() {
    let dir = temp_dir();
    write_file(
        &dir,
        "manifest.json",
        r#"{"name":"button","version":"1.0.0"}"#,
    );
    write_file(&dir, "button.html", "<button>Hi</button>");

    package_component(&dir, None, false, Output::Text).unwrap();
    package_component(&dir, Some(Some("1.1.0".to_string())), false, Output::Text).unwrap();

    let root_manifest = std::fs::read_to_string(dir.join("manifest.json")).unwrap();
    assert!(root_manifest.contains("\"version\":\"1.1.0\""));
    assert!(dir.join("dist/v1.0.0/button.html").is_file());
    assert!(dir.join("dist/v1.1.0/button.html").is_file());
}

#[test]
fn bump_rejects_current_version() {
    let dir = temp_dir();
    write_file(
        &dir,
        "manifest.json",
        r#"{"name":"button","version":"1.0.0"}"#,
    );
    write_file(&dir, "button.html", "<button>Hi</button>");

    let err =
        package_component(&dir, Some(Some("1.0.0".to_string())), false, Output::Text).unwrap_err();
    assert!(err.to_string().contains("same as the current version"));
}

#[test]
fn bump_rejects_existing_version() {
    let dir = temp_dir();
    write_file(
        &dir,
        "manifest.json",
        r#"{"name":"button","version":"1.0.0"}"#,
    );
    write_file(&dir, "button.html", "<button>Hi</button>");

    package_component(&dir, None, false, Output::Text).unwrap();
    package_component(&dir, Some(Some("1.1.0".to_string())), false, Output::Text).unwrap();
    let err =
        package_component(&dir, Some(Some("1.0.0".to_string())), false, Output::Text).unwrap_err();
    assert!(err.to_string().contains("already exists"));
}

#[test]
fn dry_run_with_html_skips_writes() {
    let dir = temp_dir();
    write_file(
        &dir,
        "manifest.json",
        r#"{"name":"button","version":"1.0.0"}"#,
    );
    write_file(&dir, "button.html", "<button>Hi</button>");
    package_component(&dir, None, true, Output::Text).unwrap();
    assert!(!dir.join("dist").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn packages_typescript_sibling_as_javascript() {
    let dir = temp_dir();
    write_file(
        &dir,
        "manifest.json",
        r#"{"name":"button","version":"1.0.0"}"#,
    );
    write_file(&dir, "button.html", "<button>Hi</button>");
    write_file(&dir, "button.ts", "const x: number = 1;");

    package_component(&dir, None, false, Output::Text).unwrap();

    assert!(dir.join("dist/v1.0.0/button.html").is_file());
    assert!(dir.join("dist/v1.0.0/button.js").is_file());
    assert!(!dir.join("dist/v1.0.0/button.ts").exists());

    let js = std::fs::read_to_string(dir.join("dist/v1.0.0/button.js")).unwrap();
    assert!(js.contains("const x = 1"));
    assert!(!js.contains(": number"));
}

#[test]
fn run_covers_success_failure_and_dry_run() {
    let dir = temp_dir();
    write_file(
        &dir,
        "manifest.json",
        r#"{"name":"button","version":"1.0.0"}"#,
    );
    write_file(&dir, "button.js", "export const x = 1;");

    assert_eq!(run(&dir, None, false, Output::Text), ExitCode::SUCCESS);
    assert_eq!(run(&dir, None, true, Output::Json), ExitCode::SUCCESS);

    let missing = dir.join("missing");
    assert_eq!(run(&missing, None, false, Output::Text), ExitCode::FAILURE);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn packages_javascript_and_dependencies() {
    let dir = temp_dir();
    write_file(
        &dir,
        "manifest.json",
        r#"{"name":"button","version":"1.0.0","dependencies":["icon@1.0.0"]}"#,
    );
    write_file(&dir, "button.html", "<button>Hi</button>");
    write_file(&dir, "button.js", "export const x = 1;");

    package_component(&dir, None, false, Output::Text).unwrap();
    let manifest = std::fs::read_to_string(dir.join("dist/v1.0.0/manifest.json")).unwrap();
    assert!(manifest.contains("dependencies"));
    assert!(manifest.contains("icon@1.0.0"));
    assert!(dir.join("dist/v1.0.0/button.js").is_file());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn ts_shadow_warns_in_text_mode_only() {
    let dir = temp_dir();
    write_file(
        &dir,
        "manifest.json",
        r#"{"name":"button","version":"1.0.0"}"#,
    );
    write_file(&dir, "button.ts", "const x: number = 1;");
    write_file(&dir, "button.js", "const x = 1;");

    package_component(&dir, None, false, Output::Text).unwrap();
    package_component(&dir, Some(Some("1.1.0".to_string())), true, Output::Json).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn reports_manifest_and_compile_errors() {
    let dir = temp_dir();
    write_file(&dir, "manifest.json", "[]");
    let err = package_component(&dir, None, false, Output::Text).unwrap_err();
    assert!(err.to_string().contains("must be a JSON object"));

    let dir2 = temp_dir();
    write_file(
        &dir2,
        "manifest.json",
        r#"{"name":"button","version":"1.0.0"}"#,
    );
    write_file(&dir2, "button.ts", "const x: = ;");
    let err = package_component(&dir2, None, false, Output::Text).unwrap_err();
    assert!(err.to_string().contains("cannot compile TypeScript"));

    let dir3 = temp_dir();
    write_file(
        &dir3,
        "manifest.json",
        r#"{"name":"button","version":"1.0.0"}"#,
    );
    write_file(&dir3, "button.html", "<button>Hi</button>");
    write_file(&dir3, "button.ts", "const x: number = 1;");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut permissions = std::fs::metadata(dir3.join("button.ts"))
            .unwrap()
            .permissions();
        permissions.set_mode(0o000);
        std::fs::set_permissions(dir3.join("button.ts"), permissions).unwrap();
    }
    let err = package_component(&dir3, None, false, Output::Text).unwrap_err();
    assert!(err.to_string().contains("cannot read"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut permissions = std::fs::metadata(dir3.join("button.ts"))
            .unwrap()
            .permissions();
        permissions.set_mode(0o644);
        std::fs::set_permissions(dir3.join("button.ts"), permissions).unwrap();
    }

    let dir4 = temp_dir();
    write_file(
        &dir4,
        "manifest.json",
        r#"{"name":"button","version":"1.0.0"}"#,
    );
    write_file(&dir4, "button.js", "export const x = 1;");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut permissions = std::fs::metadata(dir4.join("button.js"))
            .unwrap()
            .permissions();
        permissions.set_mode(0o000);
        std::fs::set_permissions(dir4.join("button.js"), permissions).unwrap();
    }
    let err = package_component(&dir4, None, false, Output::Text).unwrap_err();
    assert!(err.to_string().contains("cannot read"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut permissions = std::fs::metadata(dir4.join("button.js"))
            .unwrap()
            .permissions();
        permissions.set_mode(0o644);
        std::fs::set_permissions(dir4.join("button.js"), permissions).unwrap();
    }

    let dir5 = temp_dir();
    write_file(
        &dir5,
        "manifest.json",
        r#"{"name":"button","version":"1.0.0"}"#,
    );
    write_file(&dir5, "button.html", "<button>Hi</button>");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let path = dir5.join("button.html");
        let mut permissions = std::fs::metadata(&path).unwrap().permissions();
        permissions.set_mode(0o000);
        std::fs::set_permissions(&path, permissions).unwrap();
    }
    let err = package_component(&dir5, None, false, Output::Text).unwrap_err();
    assert!(err.to_string().contains("cannot read"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let path = dir5.join("button.html");
        let mut permissions = std::fs::metadata(&path).unwrap().permissions();
        permissions.set_mode(0o644);
        std::fs::set_permissions(&path, permissions).unwrap();
    }

    let dir6 = temp_dir();
    write_file(
        &dir6,
        "manifest.json",
        r#"{"name":"button","version":"1.0.0"}"#,
    );
    write_file(&dir6, "button.html", "<button>Hi</button>");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let path = dir6.join("manifest.json");
        let mut permissions = std::fs::metadata(&path).unwrap().permissions();
        permissions.set_mode(0o444);
        std::fs::set_permissions(&path, permissions).unwrap();
    }
    let err =
        package_component(&dir6, Some(Some("2.0.0".to_string())), false, Output::Text).unwrap_err();
    assert!(err.to_string().contains("cannot write"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let path = dir6.join("manifest.json");
        let mut permissions = std::fs::metadata(&path).unwrap().permissions();
        permissions.set_mode(0o644);
        std::fs::set_permissions(&path, permissions).unwrap();
    }

    let dir7 = temp_dir();
    write_file(
        &dir7,
        "manifest.json",
        r#"{"name":"button","version":"1.0.0"}"#,
    );
    write_file(&dir7, "button.ts", "const x: number = 1;");
    std::fs::create_dir_all(dir7.join("dist/v1.0.0/button.js")).unwrap();
    let err = package_component(&dir7, None, false, Output::Text).unwrap_err();
    assert!(err.to_string().contains("cannot write"));

    for dir in [&dir, &dir2, &dir3, &dir4, &dir5, &dir6, &dir7] {
        let _ = std::fs::remove_dir_all(dir);
    }
}

#[test]
fn reports_dist_creation_and_write_errors() {
    let dir = temp_dir();
    write_file(
        &dir,
        "manifest.json",
        r#"{"name":"button","version":"1.0.0"}"#,
    );
    write_file(&dir, "button.html", "<button>Hi</button>");
    write_file(&dir, "dist", "blocker");
    let err = package_component(&dir, None, false, Output::Text).unwrap_err();
    assert!(err.to_string().contains("cannot create"));

    let dir2 = temp_dir();
    write_file(
        &dir2,
        "manifest.json",
        r#"{"name":"button","version":"1.0.0"}"#,
    );
    write_file(&dir2, "button.html", "<button>Hi</button>");
    std::fs::create_dir_all(dir2.join("dist/v1.0.0/button.html")).unwrap();
    let err = package_component(&dir2, None, false, Output::Text).unwrap_err();
    assert!(err.to_string().contains("cannot write"));

    let dir3 = temp_dir();
    write_file(
        &dir3,
        "manifest.json",
        r#"{"name":"button","version":"1.0.0"}"#,
    );
    write_file(&dir3, "button.html", "<button>Hi</button>");
    std::fs::create_dir_all(dir3.join("dist/v1.0.0/manifest.json")).unwrap();
    let err = package_component(&dir3, None, false, Output::Text).unwrap_err();
    assert!(err.to_string().contains("cannot write"));

    let dir4 = temp_dir();
    write_file(
        &dir4,
        "manifest.json",
        r#"{"name":"button","version":"1.0.0"}"#,
    );
    write_file(&dir4, "button.js", "export const x = 1;");
    std::fs::create_dir_all(dir4.join("dist/v1.0.0/button.js")).unwrap();
    let err = package_component(&dir4, None, false, Output::Text).unwrap_err();
    assert!(err.to_string().contains("cannot write"));

    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&dir2);
    let _ = std::fs::remove_dir_all(&dir3);
    let _ = std::fs::remove_dir_all(&dir4);
}

#[test]
fn manifest_parser_reports_each_field_error() {
    use super::manifest::parse_manifest;

    let cases = [
        ("[]", "must be a JSON object"),
        (r#"{"version":"1"}"#, "missing `name`"),
        (r#"{"name":1,"version":"1"}"#, "`name` must be a string"),
        (r#"{"name":"a"}"#, "missing `version`"),
        (r#"{"name":"a","version":1}"#, "`version` must be a string"),
        (
            r#"{"name":"a","version":"1","dependencies":"x"}"#,
            "`dependencies` must be an array",
        ),
        (
            r#"{"name":"a","version":"1","dependencies":[1]}"#,
            "dependency at index 0 must be a string",
        ),
    ];

    for (source, expected) in cases {
        let err = parse_manifest(source).unwrap_err();
        assert!(
            err.to_string().contains(expected),
            "expected `{expected}` in `{err}` for {source}"
        );
    }

    let (name, version, deps) =
        parse_manifest(r#"{"name":"a","version":"1","dependencies":["b"]}"#).unwrap();
    assert_eq!(name, "a");
    assert_eq!(version, "1");
    assert_eq!(deps, vec!["b".to_string()]);
}

#[test]
fn version_manifest_serializes_dependencies() {
    use super::manifest::VersionManifest;

    let manifest = VersionManifest {
        name: "a".to_string(),
        version: "1".to_string(),
        hash: "h".to_string(),
        files: BTreeMap::from([("a.html".to_string(), "x".to_string())]),
        dependencies: vec!["b".to_string()],
    };
    let json = manifest.to_json();
    assert!(json.contains("\"dependencies\":[\"b\"]"));
    assert!(json.contains("\"files\":{\"a.html\":\"x\"}"));
}

#[test]
fn write_bumped_manifest_covers_dry_run_and_write_error() {
    use super::bump::write_bumped_manifest;

    let dir = temp_dir();
    let path = dir.join("manifest.json");
    write_bumped_manifest(&path, "a", "2", &[], true).unwrap();
    assert!(!path.exists());

    std::fs::create_dir_all(&path).unwrap();
    let err = write_bumped_manifest(&path, "a", "2", &["b".to_string()], false).unwrap_err();
    assert!(err.to_string().contains("cannot write"));
    let _ = std::fs::remove_dir_all(&dir);
}

struct FailWrite;

impl std::io::Write for FailWrite {
    fn write(&mut self, _buf: &[u8]) -> std::io::Result<usize> {
        Err(std::io::Error::other("write failed"))
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

struct FailFlush;

impl std::io::Write for FailFlush {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Err(std::io::Error::other("flush failed"))
    }
}

struct FailRead;

impl std::io::Read for FailRead {
    fn read(&mut self, _buf: &mut [u8]) -> std::io::Result<usize> {
        Err(std::io::Error::other("read failed"))
    }
}

impl std::io::BufRead for FailRead {
    fn fill_buf(&mut self) -> std::io::Result<&[u8]> {
        Err(std::io::Error::other("read failed"))
    }

    fn consume(&mut self, _amt: usize) {}
}

#[test]
fn bump_prompt_covers_inputs_and_io_errors() {
    use super::bump::{ensure_no_matching_version, resolve_bump_version_with};
    use std::io::Cursor;

    let dir = temp_dir();
    let mut out = Vec::new();
    let version = resolve_bump_version_with(
        &dir,
        "1.0.0",
        None,
        &mut Cursor::new(b" 1.1.0 \n"),
        &mut out,
    )
    .unwrap();
    assert_eq!(version, "1.1.0");
    assert!(String::from_utf8(out).unwrap().contains("Current version"));

    let err = resolve_bump_version_with(
        &dir,
        "1.0.0",
        None,
        &mut Cursor::new(b"\n"),
        &mut Vec::new(),
    )
    .unwrap_err();
    assert!(err.to_string().contains("cannot be empty"));

    let err = resolve_bump_version_with(
        &dir,
        "1.0.0",
        None,
        &mut Cursor::new(b"1.1.0\n"),
        &mut FailWrite,
    )
    .unwrap_err();
    assert!(err.to_string().contains("cannot write prompt"));

    let err = resolve_bump_version_with(
        &dir,
        "1.0.0",
        None,
        &mut Cursor::new(b"1.1.0\n"),
        &mut FailFlush,
    )
    .unwrap_err();
    assert!(err.to_string().contains("cannot flush prompt"));

    let err =
        resolve_bump_version_with(&dir, "1.0.0", None, &mut FailRead, &mut Vec::new()).unwrap_err();
    assert!(err.to_string().contains("cannot read version"));

    let entries: Vec<std::io::Result<std::fs::DirEntry>> =
        vec![Err(std::io::Error::other("bad entry"))];
    let err =
        ensure_no_matching_version(entries.into_iter(), Path::new("dist"), "1.0.0").unwrap_err();
    assert!(err.to_string().contains("cannot read dist entry"));

    let dist = dir.join("dist");
    std::fs::create_dir_all(&dist).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut permissions = std::fs::metadata(&dist).unwrap().permissions();
        permissions.set_mode(0o000);
        std::fs::set_permissions(&dist, permissions).unwrap();
    }
    let err = resolve_bump_version_with(
        &dir,
        "1.0.0",
        Some("2.0.0".to_string()),
        &mut Cursor::new(b""),
        &mut Vec::new(),
    )
    .unwrap_err();
    assert!(err.to_string().contains("cannot read"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut permissions = std::fs::metadata(&dist).unwrap().permissions();
        permissions.set_mode(0o755);
        std::fs::set_permissions(&dist, permissions).unwrap();
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn packages_directory_sidecar_and_normalizes_flat_sidecar_to_types_ts() {
    let dir = temp_dir();
    write_file(
        &dir,
        "manifest.json",
        r#"{"name":"button","version":"1.0.0"}"#,
    );
    write_file(&dir, "button.html", "<button>Hi</button>");
    write_file(&dir, "types.ts", "export type Props = { label: string };\n");

    package_component(&dir, None, false, Output::Text).unwrap();
    assert_eq!(
        std::fs::read_to_string(dir.join("dist/v1.0.0/types.ts")).unwrap(),
        "export type Props = { label: string };\n"
    );
    let manifest = std::fs::read_to_string(dir.join("dist/v1.0.0/manifest.json")).unwrap();
    assert!(manifest.contains("\"types.ts\""), "{manifest}");

    let flat_dir = temp_dir();
    write_file(
        &flat_dir,
        "manifest.json",
        r#"{"name":"button","version":"1.0.0"}"#,
    );
    write_file(&flat_dir, "button.html", "<button>Hi</button>");
    write_file(
        &flat_dir,
        "button.types.ts",
        "export type Props = { label: string };\n",
    );
    package_component(&flat_dir, None, false, Output::Text).unwrap();
    assert!(flat_dir.join("dist/v1.0.0/types.ts").is_file());
    assert!(!flat_dir.join("dist/v1.0.0/button.types.ts").exists());

    let dry = temp_dir();
    write_file(
        &dry,
        "manifest.json",
        r#"{"name":"button","version":"1.0.0"}"#,
    );
    write_file(&dry, "button.html", "<button>Hi</button>");
    write_file(&dry, "types.ts", "export type Props = { label: string };\n");
    package_component(&dry, None, true, Output::Text).unwrap();
    assert!(!dry.join("dist").exists());
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&flat_dir);
    let _ = std::fs::remove_dir_all(&dry);
}

#[test]
fn rejects_invalid_sidecar_with_located_diagnostics() {
    let dir = temp_dir();
    write_file(
        &dir,
        "manifest.json",
        r#"{"name":"button","version":"1.0.0"}"#,
    );
    write_file(&dir, "button.html", "<button>Hi</button>");
    write_file(&dir, "types.ts", "export type Props = string;\n");

    let err = package_component(&dir, None, false, Output::Text).unwrap_err();
    let text = err.to_string();
    assert!(text.contains("types.ts:1:"), "{text}");
    assert!(text.contains("must be an object type literal"), "{text}");
    assert!(!dir.join("dist").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn reports_sidecar_read_errors() {
    use std::os::unix::fs::PermissionsExt;
    let dir = temp_dir();
    write_file(
        &dir,
        "manifest.json",
        r#"{"name":"button","version":"1.0.0"}"#,
    );
    write_file(&dir, "button.html", "<button>Hi</button>");
    write_file(&dir, "types.ts", "export type Props = { label: string };\n");
    let mut permissions = std::fs::metadata(dir.join("types.ts"))
        .unwrap()
        .permissions();
    permissions.set_mode(0o000);
    std::fs::set_permissions(dir.join("types.ts"), permissions).unwrap();
    let err = package_component(&dir, None, false, Output::Text).unwrap_err();
    assert!(err.to_string().contains("cannot read"), "{err}");
    let mut permissions = std::fs::metadata(dir.join("types.ts"))
        .unwrap()
        .permissions();
    permissions.set_mode(0o644);
    std::fs::set_permissions(dir.join("types.ts"), permissions).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}
