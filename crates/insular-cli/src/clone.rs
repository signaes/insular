//! The `insular component clone` command.
//!
//! Copies the root development files of a versioned component into the local
//! `components/<name>/` directory as an editable fork. No hash verification is
//! performed and no lock-file entry is written.

use std::path::Path;
use std::process::ExitCode;

use serde::Serialize;

use crate::add::{Source, resolve_manifests};
use crate::output::Output;

/// Structured output for `insular component clone`.
#[derive(Serialize)]
struct CloneResult {
    ok: bool,
    name: String,
    version: String,
    target_dir: String,
}

/// Run `insular component clone <url-or-path> [--dir <components-dir>] [--as <name>]`.
pub fn run(
    source: &str,
    components_dir: &Path,
    as_name: Option<&str>,
    dry_run: bool,
    out: Output,
) -> ExitCode {
    if let Err(err) = clone_component(source, components_dir, as_name, dry_run, out) {
        out.error(&err);
        return ExitCode::FAILURE;
    }

    ExitCode::SUCCESS
}

fn clone_component(
    source: &str,
    components_dir: &Path,
    as_name: Option<&str>,
    dry_run: bool,
    out: Output,
) -> Result<(), String> {
    let source = Source::parse(source)?;
    let resolved_source = source.resolve()?;
    let resolved = resolve_manifests(&resolved_source)?;
    let original_name = resolved.name;
    let name = as_name.unwrap_or(&original_name).to_string();
    let version = resolved.version;

    if let Some(as_name) = as_name {
        crate::add::validate_as_name(as_name)?;
    }

    let target_dir = components_dir.join(&name);
    if target_dir.exists() {
        return Err(format!(
            "component directory `{}` already exists; remove it before cloning",
            target_dir.display()
        ));
    }

    if !dry_run {
        std::fs::create_dir_all(&target_dir)
            .map_err(|err| format!("cannot create `{}`: {err}", target_dir.display()))?;
    }

    let src_html_name = format!("{original_name}.html");
    let src_css_name = format!("{original_name}.css");
    let src_ts_name = format!("{original_name}.ts");
    let src_js_name = format!("{original_name}.js");
    let out_html_name = format!("{name}.html");
    let out_css_name = format!("{name}.css");
    let out_ts_name = format!("{name}.ts");
    let out_js_name = format!("{name}.js");

    if dry_run {
        let _ = resolved_source.fetch_root_file(&src_html_name)?;
        let _ = resolved_source.fetch_root_file(&src_css_name)?;
        let _ = resolved_source.fetch_root_file(&src_ts_name)?;
        let _ = resolved_source.fetch_root_file(&src_js_name)?;
    } else {
        write_if_present(
            &resolved_source,
            &target_dir,
            &src_html_name,
            &out_html_name,
        )?;
        write_if_present(&resolved_source, &target_dir, &src_css_name, &out_css_name)?;

        let ts_bytes = resolved_source.fetch_root_file(&src_ts_name)?;
        let js_bytes = resolved_source.fetch_root_file(&src_js_name)?;

        match (ts_bytes, js_bytes) {
            (Some(ts), Some(_)) => {
                if matches!(out, Output::Text) {
                    eprintln!(
                        "warning: both `{src_ts_name}` and `{src_js_name}` exist; using `{src_ts_name}`"
                    );
                }
                write_file(&target_dir, &out_ts_name, &ts)?;
            }
            (Some(ts), None) => write_file(&target_dir, &out_ts_name, &ts)?,
            (None, Some(js)) => write_file(&target_dir, &out_js_name, &js)?,
            (None, None) => {}
        }
    }

    let verb = if dry_run { "Would clone" } else { "Cloned" };
    let target_dir_string = target_dir.display().to_string();
    out.print(
        &format!(
            "{verb} `{name}` version `{version}` into `{}`",
            target_dir.display()
        ),
        &CloneResult {
            ok: true,
            name: name.clone(),
            version: version.clone(),
            target_dir: target_dir_string,
        },
    );

    Ok(())
}

fn write_if_present(
    source: &crate::add::ResolvedSource,
    target_dir: &Path,
    source_name: &str,
    output_name: &str,
) -> Result<(), String> {
    if let Some(bytes) = source.fetch_root_file(source_name)? {
        write_file(target_dir, output_name, &bytes)?;
    }
    Ok(())
}

fn write_file(target_dir: &Path, file_name: &str, bytes: &[u8]) -> Result<(), String> {
    let path = target_dir.join(file_name);
    std::fs::write(&path, bytes).map_err(|err| format!("cannot write `{}`: {err}", path.display()))
}

#[cfg(test)]
mod tests {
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

        assert!(err.contains("already exists"));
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
            std::fs::read_to_string(components_dir.join("shadcn-button/shadcn-button.html"))
                .unwrap(),
            "<button>Click me</button>"
        );
        assert_eq!(
            std::fs::read_to_string(components_dir.join("shadcn-button/shadcn-button.css"))
                .unwrap(),
            "button { color: red; }"
        );
        assert_eq!(
            std::fs::read_to_string(components_dir.join("shadcn-button/shadcn-button.ts")).unwrap(),
            "export function init() {}"
        );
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

        assert!(err.contains("invalid `--as` name"));
    }
}
