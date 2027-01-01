use std::collections::BTreeMap;

use oxc_allocator::Allocator;
use oxc_ast::ast::{ImportDeclaration, ImportDeclarationSpecifier, Statement};
use oxc_parser::Parser;
use oxc_span::SourceType;

use super::map::{SymbolMap, module_export_name, symbol_map};
use crate::site::text::literal_text;
use crate::site::tsx::relative_url;

/// Rewrite named imports from the runtime barrel to direct runtime module
/// files when every imported symbol can be resolved.
///
/// Unknown symbols, namespace/default imports, side-effect imports and
/// unparseable sources keep the original import so the full barrel stays a
/// safe fallback.
pub(crate) fn rewrite_runtime_imports(code: &str, importer_output: &str) -> String {
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, code, SourceType::mjs()).parse();

    if !parsed.diagnostics.is_empty() {
        return code.to_string();
    }

    let symbols = symbol_map();
    let runtime_specifier = relative_url(importer_output, "islands/runtime.js");
    let mut replacements: Vec<(usize, usize, String)> = Vec::new();

    for statement in &parsed.program.body {
        let Statement::ImportDeclaration(import) = statement else {
            continue;
        };

        if !is_runtime_specifier(&literal_text(&import.source), &runtime_specifier) {
            continue;
        }

        let Some(replacement) = rewrite_import(import, importer_output, symbols) else {
            continue;
        };

        replacements.push((
            import.span.start as usize,
            import.span.end as usize,
            replacement,
        ));
    }

    apply_replacements(code, &replacements)
}

fn is_runtime_specifier(specifier: &str, runtime_relative: &str) -> bool {
    specifier == "@insular/runtime" || specifier == runtime_relative
}

fn rewrite_import(
    import: &ImportDeclaration<'_>,
    importer_output: &str,
    symbols: &SymbolMap,
) -> Option<String> {
    let specifiers = import.specifiers.as_ref()?;

    if specifiers.is_empty() {
        return None;
    }

    let mut by_module: BTreeMap<&'static str, Vec<String>> = BTreeMap::new();

    for specifier in specifiers {
        let ImportDeclarationSpecifier::ImportSpecifier(named) = specifier else {
            return None;
        };
        let imported = module_export_name(&named.imported);
        let module = *symbols.get(&imported)?;
        let local = named.local.name.as_str();
        let rendered = if imported == local {
            local.to_string()
        } else {
            format!("{imported} as {local}")
        };

        by_module.entry(module).or_default().push(rendered);
    }

    let imports: Vec<String> = by_module
        .into_iter()
        .map(|(module, names)| {
            let path = relative_url(importer_output, &format!("islands/{module}"));
            format!("import {{ {} }} from \"{path}\";", names.join(", "))
        })
        .collect();

    Some(imports.join("\n"))
}

fn apply_replacements(code: &str, replacements: &[(usize, usize, String)]) -> String {
    if replacements.is_empty() {
        return code.to_string();
    }

    let mut output = String::with_capacity(code.len() + replacements.len() * 32);
    let mut cursor = 0;

    for (start, end, replacement) in replacements {
        output.push_str(&code[cursor..*start]);
        output.push_str(replacement);
        cursor = *end;
    }

    output.push_str(&code[cursor..]);

    output
}
