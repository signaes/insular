//! Helper for spike 007: HTML component -> JS view, and HTML template rendering.
use std::collections::BTreeMap;
use std::path::Path;
use std::process::ExitCode;

use insular::site::js_view_codegen::generate_view;
use insular_core::Value;
use insular_core::template::analyze::{Aliases, analyze, analyze_with_aliases};
use insular_core::template::ast::AnalyzedSlots;
use insular_core::template::render::render;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(command) = args.first().map(String::as_str) else {
        eprintln!("usage: spike-interop <html-to-view|render-html> ...");
        return ExitCode::from(2);
    };
    match command {
        "html-to-view" => {
            let (Some(input), Some(output)) = (args.get(1).cloned(), args.get(2).cloned()) else {
                eprintln!("usage: html-to-view <component.html> <out.js>");
                return ExitCode::from(2);
            };
            let source = match std::fs::read_to_string(&input) {
                Ok(source) => source,
                Err(err) => { eprintln!("read {input}: {err}"); return ExitCode::from(1); }
            };
            let template = match analyze(&source, Path::new(&input)) {
                Ok(template) => template,
                Err(err) => { eprintln!("analyze {input}: {err}"); return ExitCode::from(1); }
            };
            match generate_view(&template) {
                Ok(code) => {
                    let code = code.replace("from \"@insular/runtime\"", "from \"./insular-runtime.js\"");
                    if let Err(err) = std::fs::write(&output, code) {
                        eprintln!("write {output}: {err}");
                        return ExitCode::from(1);
                    }
                    println!("view generated: {output}");
                    ExitCode::SUCCESS
                }
                Err(err) => { eprintln!("generate_view {input}: {err:?}"); ExitCode::from(1) }
            }
        }
        "render-html" => {
            let Some(input) = args.get(1).cloned() else {
                eprintln!("usage: render-html <file.html> [key=value ...]");
                return ExitCode::from(2);
            };
            let source = match std::fs::read_to_string(&input) {
                Ok(source) => source,
                Err(err) => { eprintln!("read {input}: {err}"); return ExitCode::from(1); }
            };
            let mut components_root: Option<String> = None;
            let mut props: BTreeMap<String, Value> = BTreeMap::new();
            let mut index = 2;
            while index < args.len() {
                if args[index] == "--components-root" {
                    components_root = args.get(index + 1).cloned();
                    index += 2;
                    continue;
                }
                if let Some((key, value)) = args[index].split_once('=') {
                    props.insert(key.to_string(), Value::from(value.to_string()));
                }
                index += 1;
            }
            let mut aliases = Aliases::new();
            if let Some(root) = components_root {
                aliases = aliases.with_components_root(root);
            }
            let template = match analyze_with_aliases(&source, Path::new(&input), &aliases) {
                Ok(template) => template,
                Err(err) => { eprintln!("analyze {input}: {err}"); return ExitCode::from(1); }
            };
            let html = render(&template, &props, &AnalyzedSlots::default());
            println!("{html}");
            ExitCode::SUCCESS
        }
        other => {
            eprintln!("unknown command {other}");
            ExitCode::from(2)
        }
    }
}
