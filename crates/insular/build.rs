#![deny(clippy::unwrap_used, clippy::expect_used)]

#[cfg(feature = "site")]
use std::path::{Path, PathBuf};

#[cfg(feature = "site")]
use oxc_allocator::Allocator;
#[cfg(feature = "site")]
use oxc_codegen::{Codegen, CodegenOptions};
#[cfg(feature = "site")]
use oxc_minifier::{MangleOptions, Minifier, MinifierOptions};
#[cfg(feature = "site")]
use oxc_parser::Parser;
#[cfg(feature = "site")]
use oxc_semantic::SemanticBuilder;
#[cfg(feature = "site")]
use oxc_span::SourceType;
#[cfg(feature = "site")]
use oxc_transformer::{TransformOptions, Transformer};

/// How a transpiled module's top-level bindings will be used at runtime.
#[cfg(feature = "site")]
#[derive(Clone, Copy, PartialEq, Eq)]
enum ModuleMode {
    /// Loaded directly as an ES module, so private top-level names can be mangled.
    Standalone,
    /// Concatenated into a feature bundle, so top-level names stay stable for
    /// cross-module references and the bundle assembler.
    Concatenated,
}

#[cfg(feature = "site")]
const RUNTIME_SRC: &str = "js/runtime/src";
#[cfg(feature = "site")]
const RUNTIME_DIST: &str = "js/runtime/dist";
#[cfg(feature = "site")]
const RUNTIME_MOTION_SRC: &str = "js/runtime/src/motion";
#[cfg(feature = "site")]
const RUNTIME_MOTION_DIST: &str = "js/runtime/dist/motion";
#[cfg(feature = "site")]
const SALT_SRC: &str = "js/salt/src";
#[cfg(feature = "site")]
const SALT_DIST: &str = "js/salt/dist";

fn main() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::var_os("CARGO_FEATURE_SITE").is_none() {
        return Ok(());
    }

    #[cfg(feature = "site")]
    {
        transpile_flat_dir(Path::new(RUNTIME_SRC), Path::new(RUNTIME_DIST), |stem| {
            if stem == "mod" {
                "runtime.js".to_string()
            } else {
                format!("{stem}.js")
            }
        })?;

        transpile_tree(
            Path::new(RUNTIME_MOTION_SRC),
            Path::new(RUNTIME_MOTION_DIST),
        )?;

        transpile_tree(Path::new(SALT_SRC), Path::new(SALT_DIST))?;
    }

    Ok(())
}

#[cfg(feature = "site")]
fn transpile_flat_dir(
    src_dir: &Path,
    dist_dir: &Path,
    out_name_for: impl Fn(&str) -> String,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut entries: Vec<_> = std::fs::read_dir(src_dir)
        .map_err(|err| format!("cannot read source dir `{}`: {err}", src_dir.display()))?
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| path.extension().and_then(|ext| ext.to_str()) == Some("ts"))
        .collect();
    entries.sort();

    std::fs::create_dir_all(dist_dir)
        .map_err(|err| format!("cannot create dist dir `{}`: {err}", dist_dir.display()))?;

    let mut expected: Vec<String> = Vec::with_capacity(entries.len());

    for src_path in &entries {
        let source = std::fs::read_to_string(src_path)
            .map_err(|err| format!("cannot read {}: {err}", src_path.display()))?;
        let output = transpile(&source, src_path, ModuleMode::Standalone);

        let Some(stem) = src_path.file_stem().and_then(|s| s.to_str()) else {
            return Err(format!("invalid source file name: {}", src_path.display()).into());
        };
        let out_name = out_name_for(stem);
        expected.push(out_name.clone());

        let out_path = dist_dir.join(&out_name);
        std::fs::write(&out_path, output)
            .map_err(|err| format!("cannot write {}: {err}", out_path.display()))?;

        println!("cargo:rerun-if-changed={}", src_path.display());
    }

    remove_stale_js(dist_dir, &expected);
    Ok(())
}

#[cfg(feature = "site")]
fn transpile_tree(src_dir: &Path, dist_dir: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let mut expected = Vec::new();

    for entry in collect_ts_files(src_dir)? {
        let src_path = &entry.path;

        if src_path.extension().and_then(|ext| ext.to_str()) != Some("ts") {
            continue;
        }

        let relative = src_path.strip_prefix(src_dir).map_err(|err| {
            format!(
                "path `{}` is not under `{}`: {err}",
                src_path.display(),
                src_dir.display()
            )
        })?;
        let out_relative = relative.with_extension("js");
        let out_path = dist_dir.join(&out_relative);

        let source = std::fs::read_to_string(src_path)
            .map_err(|err| format!("cannot read {}: {err}", src_path.display()))?;
        let output = transpile(&source, src_path, ModuleMode::Concatenated);

        if let Some(parent) = out_path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|err| format!("cannot create dist dir: {err}"))?;
        }
        std::fs::write(&out_path, output)
            .map_err(|err| format!("cannot write {}: {err}", out_path.display()))?;

        expected.push(out_relative.to_string_lossy().into_owned());
        println!("cargo:rerun-if-changed={}", src_path.display());
    }

    remove_stale_js(dist_dir, &expected);
    Ok(())
}

#[cfg(feature = "site")]
fn collect_ts_files(dir: &Path) -> Result<Vec<JsEntry>, Box<dyn std::error::Error>> {
    let mut entries = Vec::new();
    collect_entries(dir, &mut entries)?;
    entries.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(entries)
}

#[cfg(feature = "site")]
fn collect_entries(dir: &Path, out: &mut Vec<JsEntry>) -> Result<(), Box<dyn std::error::Error>> {
    let read_dir =
        std::fs::read_dir(dir).map_err(|err| format!("cannot read {}: {err}", dir.display()))?;

    for entry in read_dir.filter_map(|e| e.ok()) {
        let path = entry.path();

        if path.is_dir() {
            collect_entries(&path, out)?;
        } else {
            out.push(JsEntry { path });
        }
    }
    Ok(())
}

#[cfg(feature = "site")]
fn remove_stale_js(dist_dir: &Path, expected: &[String]) {
    remove_stale_js_recursive(dist_dir, dist_dir, expected);
}

#[cfg(feature = "site")]
fn remove_stale_js_recursive(root: &Path, dir: &Path, expected: &[String]) {
    let Ok(read_dir) = std::fs::read_dir(dir) else {
        return;
    };

    for entry in read_dir.filter_map(|e| e.ok()) {
        let path = entry.path();

        if path.is_dir() {
            remove_stale_js_recursive(root, &path, expected);
            continue;
        }

        if path.extension().and_then(|ext| ext.to_str()) != Some("js") {
            continue;
        }

        let name = path
            .strip_prefix(root)
            .unwrap_or(&path)
            .to_string_lossy()
            .into_owned();

        if !expected.contains(&name) {
            let _ = std::fs::remove_file(&path);
        }
    }
}

#[cfg(feature = "site")]
fn transpile(source: &str, path: &Path, mode: ModuleMode) -> String {
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, SourceType::ts()).parse();

    if !parsed.diagnostics.is_empty() {
        panic!(
            "parse errors in {}: {:?}",
            path.display(),
            parsed.diagnostics
        );
    }

    let mut program = parsed.program;
    let scoping = SemanticBuilder::new()
        .build(&program)
        .semantic
        .into_scoping();
    let options = TransformOptions::default();
    let ret =
        Transformer::new(&allocator, path, &options).build_with_scoping(scoping, &mut program);

    if !ret.diagnostics.is_empty() {
        panic!(
            "transform errors in {}: {:?}",
            path.display(),
            ret.diagnostics
        );
    }

    let mangle = MangleOptions {
        top_level: Some(mode == ModuleMode::Standalone),
        ..MangleOptions::default()
    };
    let minifier = Minifier::new(MinifierOptions {
        mangle: Some(mangle),
        ..MinifierOptions::default()
    });
    let minified = minifier.minify(&allocator, &mut program);

    let mut code = Codegen::new()
        .with_options(CodegenOptions::minify())
        .with_scoping(minified.scoping)
        .build(&program)
        .code;
    code = code.replace(".ts\"", ".js\"");
    code = code.replace(".ts'", ".js'");
    code
}

// Minimal stand-in for walkdir::DirEntry so we do not add a dependency.
#[cfg(feature = "site")]
struct JsEntry {
    path: PathBuf,
}
