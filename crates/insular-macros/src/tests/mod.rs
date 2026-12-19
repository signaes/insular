//! Tests for macro entry points, argument parsing, and module generation.

mod codegen;
mod tokens;

use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use proc_macro2::{Ident, TokenStream as TokenStream2};

static COUNTER: AtomicU64 = AtomicU64::new(0);

/// Temporary directory that cleans itself up on drop.
pub(crate) struct TempDir {
    path: PathBuf,
}

impl TempDir {
    pub(crate) fn new(label: &str) -> Self {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let path = std::env::temp_dir().join(format!("insular-macros-{label}-{n}"));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).unwrap();
        Self { path }
    }
}

impl Deref for TempDir {
    type Target = Path;

    fn deref(&self) -> &Self::Target {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

pub(crate) fn write_file(dir: &Path, rel: &str, content: &str) {
    let path = dir.join(rel);
    let parent = path.parent().unwrap();
    std::fs::create_dir_all(parent).unwrap();
    std::fs::write(path, content).unwrap();
}

pub(crate) fn ident(name: &str) -> Ident {
    Ident::new(name, proc_macro2::Span::call_site())
}

pub(crate) fn parse_tokens(source: &str) -> TokenStream2 {
    source.parse().unwrap()
}

#[test]
fn parse_args_accepts_quoted_path_and_module() {
    let (path, name) = crate::args::parse_args(parse_tokens(r#""components" as ui"#)).unwrap();
    assert_eq!(path, "components");
    assert_eq!(name.to_string(), "ui");
}

#[test]
fn parse_args_rejects_malformed_input() {
    let cases: &[(&str, &str)] = &[
        ("components as ui", "expected a string literal path"),
        ("123 as ui", "expected a quoted string path"),
        (
            r#""components" ui"#,
            "expected `as` followed by a module name",
        ),
        (r#""components" as"#, "expected a module name after `as`"),
        (
            r#""components" as ui extra"#,
            "unexpected tokens after module name",
        ),
    ];

    for (source, expected) in cases {
        let err = crate::args::parse_args(parse_tokens(source)).unwrap_err();
        assert!(err.to_string().contains(expected), "source {source}: {err}");
    }
}

#[test]
fn expand_succeeds_for_existing_directory() {
    let tokens = crate::expand(parse_tokens(r#""src" as ui"#));
    assert!(tokens.to_string().contains("pub mod ui"), "{tokens}");
}

#[test]
fn expand_reports_errors_from_arguments_and_generation() {
    let arg_error = crate::expand(parse_tokens(r#""components""#));
    assert!(arg_error.to_string().contains("expected `as`"));

    let generation_error = crate::expand(parse_tokens(r#""./missing-components" as ui"#));
    assert!(generation_error.to_string().contains("compile_error"));
}

#[test]
fn manifest_dir_from_env_handles_present_and_missing_values() {
    let path = crate::generator::manifest_dir_from_env(Ok("/tmp/./a/../proj".to_string())).unwrap();
    assert_eq!(path, PathBuf::from("/tmp/proj"));

    let err =
        crate::generator::manifest_dir_from_env(Err(std::env::VarError::NotPresent)).unwrap_err();
    assert!(err.to_string().contains("CARGO_MANIFEST_DIR must be set"));
}

#[test]
fn generate_components_reports_missing_directory_and_read_errors() {
    let dir = TempDir::new("generator-errors");
    let missing =
        crate::generator::generate_components_in(&dir, "missing", &ident("ui"), false).unwrap_err();
    assert!(
        missing
            .to_string()
            .contains("component directory does not exist")
    );

    write_file(&dir, "not-a-dir", "plain file");
    let read_error =
        crate::generator::generate_components_in(&dir, "not-a-dir", &ident("ui"), false)
            .unwrap_err();
    assert!(read_error.to_string().contains("compile_error"));

    write_file(&dir, "components/broken.html", r#"<div :if="("></div>"#);
    let parse_error =
        crate::generator::generate_components_in(&dir, "components", &ident("ui"), false)
            .unwrap_err();
    assert!(parse_error.to_string().contains("broken.html"));
}

#[test]
fn generate_components_builds_nested_modules_and_debug_output() {
    let dir = TempDir::new("generator-success");
    write_file(&dir, "components/static.html", "<p>Hi</p>");
    write_file(&dir, "components/notes.txt", "ignored");
    write_file(&dir, "components/.hidden/ignored.html", "<p>hidden</p>");
    write_file(&dir, "components/tests/ignored.html", "<p>test</p>");
    write_file(&dir, "components/dist/ignored.html", "<p>dist</p>");
    write_file(
        &dir,
        "components/my-widgets/widget.html",
        "<span>Widget</span>",
    );

    let tokens =
        crate::generator::generate_components_in(&dir, "components", &ident("ui"), true).unwrap();
    let rendered = tokens.to_string();

    assert!(rendered.contains("pub mod ui"));
    assert!(rendered.contains("pub mod my_widgets"));
    assert!(rendered.contains("Static"));

    let debug_file = dir.join("target/insular-debug.rs");
    assert_eq!(
        std::fs::read_to_string(debug_file).unwrap(),
        tokens.to_string()
    );
}
