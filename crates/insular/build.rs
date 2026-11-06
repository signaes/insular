use std::path::{Path, PathBuf};

use oxc_allocator::Allocator;
use oxc_codegen::{Codegen, CodegenOptions, IndentChar};
use oxc_parser::Parser;
use oxc_semantic::SemanticBuilder;
use oxc_span::SourceType;
use oxc_transformer::{TransformOptions, Transformer};

const RUNTIME_SRC: &str = "../../js/runtime/src";
const RUNTIME_DIST: &str = "../../js/runtime/dist";
const SALT_SRC: &str = "../../js/salt/src";
const SALT_DIST: &str = "../../js/salt/dist";

fn main() {
    transpile_flat_dir(Path::new(RUNTIME_SRC), Path::new(RUNTIME_DIST), |stem| {
        if stem == "mod" {
            "runtime.js".to_string()
        } else {
            format!("{stem}.js")
        }
    });

    transpile_tree(Path::new(SALT_SRC), Path::new(SALT_DIST));
}

fn transpile_flat_dir(src_dir: &Path, dist_dir: &Path, out_name_for: impl Fn(&str) -> String) {
    let mut entries: Vec<_> = std::fs::read_dir(src_dir)
        .expect("cannot read source dir")
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| path.extension().and_then(|ext| ext.to_str()) == Some("ts"))
        .collect();
    entries.sort();

    std::fs::create_dir_all(dist_dir).expect("cannot create dist dir");

    let mut expected: Vec<String> = Vec::with_capacity(entries.len());

    for src_path in &entries {
        let source = std::fs::read_to_string(src_path)
            .unwrap_or_else(|err| panic!("cannot read {}: {err}", src_path.display()));
        let output = transpile(&source, src_path);

        let stem = src_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_else(|| panic!("invalid source file name: {}", src_path.display()));
        let out_name = out_name_for(stem);
        expected.push(out_name.clone());

        let out_path = dist_dir.join(&out_name);
        std::fs::write(&out_path, output)
            .unwrap_or_else(|err| panic!("cannot write {}: {err}", out_path.display()));

        println!("cargo:rerun-if-changed={}", src_path.display());
    }

    remove_stale_js(dist_dir, &expected);
}

fn transpile_tree(src_dir: &Path, dist_dir: &Path) {
    let mut expected = Vec::new();

    for entry in collect_ts_files(src_dir) {
        let src_path = &entry.path;
        if src_path.extension().and_then(|ext| ext.to_str()) != Some("ts") {
            continue;
        }

        let relative = src_path
            .strip_prefix(src_dir)
            .expect("path under source dir");
        let out_relative = relative.with_extension("js");
        let out_path = dist_dir.join(&out_relative);

        let source = std::fs::read_to_string(src_path)
            .unwrap_or_else(|err| panic!("cannot read {}: {err}", src_path.display()));
        let output = transpile(&source, src_path);

        if let Some(parent) = out_path.parent() {
            std::fs::create_dir_all(parent).expect("cannot create dist dir");
        }
        std::fs::write(&out_path, output)
            .unwrap_or_else(|err| panic!("cannot write {}: {err}", out_path.display()));

        expected.push(out_relative.to_string_lossy().into_owned());
        println!("cargo:rerun-if-changed={}", src_path.display());
    }

    remove_stale_js(dist_dir, &expected);
}

fn collect_ts_files(dir: &Path) -> Vec<JsEntry> {
    let mut entries = Vec::new();
    collect_entries(dir, &mut entries);
    entries.sort_by(|a, b| a.path.cmp(&b.path));
    entries
}

fn collect_entries(dir: &Path, out: &mut Vec<JsEntry>) {
    let read_dir =
        std::fs::read_dir(dir).unwrap_or_else(|err| panic!("cannot read {}: {err}", dir.display()));
    for entry in read_dir.filter_map(|e| e.ok()) {
        let path = entry.path();
        if path.is_dir() {
            collect_entries(&path, out);
        } else {
            out.push(JsEntry { path });
        }
    }
}

fn remove_stale_js(dist_dir: &Path, expected: &[String]) {
    remove_stale_js_recursive(dist_dir, dist_dir, expected);
}

fn remove_stale_js_recursive(root: &Path, dir: &Path, expected: &[String]) {
    if let Ok(read_dir) = std::fs::read_dir(dir) {
        for entry in read_dir.filter_map(|e| e.ok()) {
            let path = entry.path();
            if path.is_dir() {
                remove_stale_js_recursive(root, &path, expected);
                continue;
            }
            if path.extension().and_then(|ext| ext.to_str()) == Some("js") {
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
    }
}

fn transpile(source: &str, path: &Path) -> String {
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, SourceType::ts()).parse();

    if !parsed.errors.is_empty() {
        panic!("parse errors in {}: {:?}", path.display(), parsed.errors);
    }

    let mut program = parsed.program;
    let scoping = SemanticBuilder::new()
        .build(&program)
        .semantic
        .into_scoping();
    let options = TransformOptions::default();
    let ret =
        Transformer::new(&allocator, path, &options).build_with_scoping(scoping, &mut program);

    if !ret.errors.is_empty() {
        panic!("transform errors in {}: {:?}", path.display(), ret.errors);
    }

    let options = CodegenOptions {
        indent_char: IndentChar::Space,
        indent_width: 2,
        ..CodegenOptions::default()
    };
    let mut code = Codegen::new().with_options(options).build(&program).code;
    code = code.replace(".ts\"", ".js\"");
    code = code.replace(".ts'", ".js'");
    code
}

// Minimal stand-in for walkdir::DirEntry so we do not add a dependency.
struct JsEntry {
    path: PathBuf,
}
