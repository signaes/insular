use std::path::Path;

use oxc_allocator::Allocator;
use oxc_codegen::{Codegen, CodegenOptions, IndentChar};
use oxc_parser::Parser;
use oxc_semantic::SemanticBuilder;
use oxc_span::SourceType;
use oxc_transformer::{TransformOptions, Transformer};

const SRC_DIR: &str = "../../js/runtime/src";
const DIST_DIR: &str = "../../js/runtime/dist";

fn main() {
    let src_dir = Path::new(SRC_DIR);
    let dist_dir = Path::new(DIST_DIR);

    let mut entries: Vec<_> = std::fs::read_dir(src_dir)
        .expect("cannot read js/runtime/src")
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| path.extension().and_then(|ext| ext.to_str()) == Some("ts"))
        .collect();
    entries.sort();

    std::fs::create_dir_all(dist_dir).expect("cannot create js/runtime/dist");

    let mut expected: Vec<String> = Vec::with_capacity(entries.len());

    for src_path in &entries {
        let source = std::fs::read_to_string(src_path)
            .unwrap_or_else(|err| panic!("cannot read {}: {err}", src_path.display()));
        let output = transpile(&source, src_path);

        let stem = src_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_else(|| panic!("invalid source file name: {}", src_path.display()));
        let out_name = if stem == "mod" {
            "runtime.js".to_string()
        } else {
            format!("{stem}.js")
        };
        expected.push(out_name.clone());

        let out_path = dist_dir.join(&out_name);
        std::fs::write(&out_path, output)
            .unwrap_or_else(|err| panic!("cannot write {}: {err}", out_path.display()));

        println!("cargo:rerun-if-changed={}", src_path.display());
    }

    // Remove stale .js files left behind by earlier transpilers.
    if let Ok(read_dir) = std::fs::read_dir(dist_dir) {
        for entry in read_dir.filter_map(|e| e.ok()) {
            let path = entry.path();
            if path.extension().and_then(|ext| ext.to_str()) == Some("js") {
                let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
                if !expected.contains(&name.to_string()) {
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
    code
}
