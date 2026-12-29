//! Spike lowerer: TSX/TS -> JS with oxc (no Node, no tsc).

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use oxc_allocator::Allocator;
use oxc_ast::ast::{
    CallExpression, Expression, IdentifierReference, ImportOrExportKind, MemberExpression,
    NewExpression,
};
use oxc_ast_visit::{Visit, walk};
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
    let code = Codegen::new().with_options(options).build(&program).code;
    Ok(rewrite_relative_imports(&code))
}

const NODE_BUILTINS: &[&str] = &[
    "assert", "async_hooks", "buffer", "child_process", "cluster", "console", "crypto",
    "dgram", "diagnostics_channel", "dns", "domain", "events", "fs", "http", "http2",
    "https", "inspector", "module", "net", "os", "path", "perf_hooks", "process",
    "punycode", "querystring", "readline", "repl", "stream", "string_decoder", "sys",
    "timers", "tls", "trace_events", "tty", "url", "util", "v8", "vm", "wasi",
    "worker_threads", "zlib",
];

fn check_imports(source: &str, path: &Path) -> Result<Vec<String>, String> {
    let allocator = Allocator::default();
    let ext = path.extension().and_then(|e| e.to_str());
    let source_type = if ext == Some("tsx") || ext == Some("jsx") {
        SourceType::tsx()
    } else {
        SourceType::ts()
    };
    let parsed = Parser::new(&allocator, source, source_type).parse();
    if !parsed.errors.is_empty() {
        return Err(format!("parse: {:?}", parsed.errors));
    }
    let mut imports = Vec::new();
    let mut errors = Vec::new();
    for statement in &parsed.program.body {
        let oxc_ast::ast::Statement::ImportDeclaration(decl) = statement else {
            continue;
        };
        if decl.import_kind == ImportOrExportKind::Type {
            continue;
        }
        let specifier = decl.source.value.as_str();
        imports.push(specifier.to_string());
        let bare = specifier.strip_prefix("node:").unwrap_or(specifier);
        let root = bare.split('/').next().unwrap_or(bare);
        if specifier.starts_with("node:") || NODE_BUILTINS.contains(&root) {
            errors.push(format!(
                "{}: Node built-in import {specifier:?} is not browser-safe for components",
                path.display()
            ));
        }
        if decl.specifiers.is_none() {
            errors.push(format!(
                "{}: side-effect-only import {specifier:?} is not allowed in components",
                path.display()
            ));
        }
    }
    if errors.is_empty() {
        Ok(imports)
    } else {
        Err(errors.join("\n"))
    }
}


fn rewrite_relative_imports(code: &str) -> String {
    let mut out = String::with_capacity(code.len() + 32);
    let mut rest = code;
    while let Some(index) = rest.find("from \"") {
        let (before, after_marker) = rest.split_at(index);
        out.push_str(before);
        out.push_str("from \"");
        let after = &after_marker[6..];
        if let Some(end) = after.find('"') {
            let specifier = &after[..end];
            let rewritten = if specifier.starts_with("./") || specifier.starts_with("../") {
                if specifier.ends_with(".html") {
                    format!("{specifier}.js")
                } else {
                    let last = specifier.rsplit('/').next().unwrap_or(specifier);
                    if last.contains('.') {
                        specifier.to_string()
                    } else {
                        format!("{specifier}.js")
                    }
                }
            } else {
                specifier.to_string()
            };
            out.push_str(&rewritten);
            out.push('"');
            rest = &after[end + 1..];
        } else {
            out.push_str(after);
            rest = "";
        }
    }
    out.push_str(rest);
    out
}


struct PurityChecker<'a> {
    path: &'a str,
    errors: Vec<String>,
}

impl<'a> PurityChecker<'a> {
    fn flag(&mut self, message: String) {
        self.errors.push(format!("{}: {message}", self.path));
    }

    fn member_chain(member: &oxc_ast::ast::StaticMemberExpression<'_>) -> Option<String> {
        let mut parts = vec![member.property.name.to_string()];
        let mut current = &member.object;
        loop {
            match current {
                Expression::Identifier(ident) => {
                    parts.push(ident.name.to_string());
                    break;
                }
                Expression::StaticMemberExpression(nested) => {
                    parts.push(nested.property.name.to_string());
                    current = &nested.object;
                }
                _ => return None,
            }
        }
        parts.reverse();
        Some(parts.join("."))
    }
}

impl<'a> Visit<'a> for PurityChecker<'a> {
    fn visit_member_expression(&mut self, it: &MemberExpression<'a>) {
        if let MemberExpression::StaticMemberExpression(member) = it {
            if let Some(chain) = Self::member_chain(member) {
                for banned in [
                    "Math.random",
                    "Date.now",
                    "performance.now",
                    "process.env",
                    "Deno.env",
                    "crypto.randomUUID",
                    "crypto.getRandomValues",
                ] {
                    if chain == banned {
                        self.flag(format!("non-deterministic access `{chain}` is not allowed in components"));
                    }
                }
            }
            let prop = member.property.name.as_str();
            if matches!(prop, "toLocaleString" | "toLocaleDateString" | "toLocaleTimeString" | "localeCompare") {
                self.flag(format!("locale-dependent `{prop}` is not allowed in components; pass formatted values as props"));
            }
        }
        walk::walk_member_expression(self, it);
    }

    fn visit_new_expression(&mut self, it: &NewExpression<'a>) {
        if let Expression::Identifier(ident) = &it.callee {
            if ident.name == "Date" && it.arguments.is_empty() {
                self.flag("non-deterministic `new Date()` without explicit timestamp is not allowed".to_string());
            }
        }
        walk::walk_new_expression(self, it);
    }

    fn visit_call_expression(&mut self, it: &CallExpression<'a>) {
        if let Expression::Identifier(ident) = &it.callee {
            if matches!(ident.name.as_str(), "fetch" | "setTimeout" | "setInterval") {
                self.flag(format!("impure call `{}()` is not allowed in components", ident.name));
            }
        }
        walk::walk_call_expression(self, it);
    }

    fn visit_identifier_reference(&mut self, it: &IdentifierReference<'a>) {
        if matches!(it.name.as_str(), "process" | "Deno" | "Intl" | "performance" | "navigator" | "window" | "document" | "crypto") {
            self.flag(format!(
                "environment/locale global `{}` is not allowed in components; pass values as props or fixtures",
                it.name
            ));
        }
        walk::walk_identifier_reference(self, it);
    }
}

fn check_purity(source: &str, path: &Path) -> Result<(), String> {
    let allocator = Allocator::default();
    let ext = path.extension().and_then(|e| e.to_str());
    let source_type = if ext == Some("tsx") || ext == Some("jsx") {
        SourceType::tsx()
    } else {
        SourceType::ts()
    };
    let parsed = Parser::new(&allocator, source, source_type).parse();
    if !parsed.errors.is_empty() {
        return Err(format!("parse: {:?}", parsed.errors));
    }
    let mut checker = PurityChecker { path: &path.display().to_string(), errors: Vec::new() };
    checker.visit_program(&parsed.program);
    if checker.errors.is_empty() { Ok(()) } else { Err(checker.errors.join("\n")) }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("--check-purity") {
        let mut failed = false;
        for input in &args[1..] {
            let path = Path::new(input);
            let source = match std::fs::read_to_string(path) {
                Ok(source) => source,
                Err(err) => { eprintln!("error reading {input}: {err}"); return ExitCode::from(1); }
            };
            match check_purity(&source, path) {
                Ok(()) => println!("pure component: {input}"),
                Err(err) => { eprintln!("{err}"); failed = true; }
            }
        }
        return if failed { ExitCode::from(1) } else { ExitCode::SUCCESS };
    }
    if args.first().map(String::as_str) == Some("--check-imports") {
        let mut failed = false;
        for input in &args[1..] {
            let path = Path::new(input);
            let source = match std::fs::read_to_string(path) {
                Ok(source) => source,
                Err(err) => {
                    eprintln!("error reading {input}: {err}");
                    return ExitCode::from(1);
                }
            };
            match check_imports(&source, path) {
                Ok(imports) => {
                    println!("allowed imports in {input}: {}", imports.join(", "));
                }
                Err(err) => {
                    eprintln!("{err}");
                    failed = true;
                }
            }
        }
        return if failed { ExitCode::from(1) } else { ExitCode::SUCCESS };
    }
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
