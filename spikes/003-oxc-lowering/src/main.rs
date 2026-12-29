//! Spike lowerer: TSX/TS -> JS with oxc (no Node, no tsc).

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use oxc_allocator::Allocator;
use oxc_codegen::{Codegen, CodegenOptions};
use oxc_parser::Parser;
use oxc_semantic::SemanticBuilder;
use oxc_span::SourceType;
use oxc_transformer::{JsxOptions, JsxRuntime, Module, TransformOptions, Transformer};

fn compile(source: &str, path: &Path) -> Result<String, String> {
    let allocator = Allocator::default();
    let source_type = if path.extension().and_then(|e| e.to_str()) == Some("tsx") {
        SourceType::tsx()
    } else {
        SourceType::ts()
    };
    let parsed = Parser::new(&allocator, source, source_type).parse();
    if !parsed.errors.is_empty() {
        return Err(format!("parse: {:?}", parsed.errors));
    }
    let mut program = parsed.program;
    let scoping = SemanticBuilder::new()
        .build(&program)
        .semantic
        .into_scoping();
    let mut options = TransformOptions::default();
    options.jsx = JsxOptions {
        runtime: JsxRuntime::Classic,
        pragma: Some("h".to_string()),
        pragma_frag: Some("h".to_string()),
        ..JsxOptions::default()
    };
    options.env.module = Module::CommonJS;
    let ret = Transformer::new(&allocator, path, &options).build_with_scoping(scoping, &mut program);
    if !ret.errors.is_empty() {
        return Err(format!("transform: {:?}", ret.errors));
    }
    let options = CodegenOptions {
        indent_char: oxc_codegen::IndentChar::Space,
        indent_width: 2,
        ..CodegenOptions::default()
    };
    let mut code = Codegen::new().with_options(options).build(&program).code;
    code = code.replace("from \"./runtime\"", "from \"./runtime.js\"");
    Ok(code)
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() < 2 {
        eprintln!("usage: spike-oxc-lower <out_dir> <file>...");
        return ExitCode::from(2);
    }
    let out_dir = PathBuf::from(&args[0]);
    if let Err(err) = std::fs::create_dir_all(&out_dir) {
        eprintln!("error: {err}");
        return ExitCode::from(1);
    }
    for input in &args[1..] {
        let path = Path::new(input);
        let source = match std::fs::read_to_string(path) {
            Ok(source) => source,
            Err(err) => {
                eprintln!("error reading {input}: {err}");
                return ExitCode::from(1);
            }
        };
        match compile(&source, path) {
            Ok(code) => {
                let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("out");
                let out_path = out_dir.join(format!("{stem}.js"));
                if let Err(err) = std::fs::write(&out_path, code) {
                    eprintln!("error writing {}: {err}", out_path.display());
                    return ExitCode::from(1);
                }
                println!("lowered {} -> {}", path.display(), out_path.display());
            }
            Err(err) => {
                eprintln!("error lowering {}: {err}", path.display());
                return ExitCode::from(1);
            }
        }
    }
    ExitCode::SUCCESS
}
