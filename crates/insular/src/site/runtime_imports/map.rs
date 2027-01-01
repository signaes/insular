use std::collections::BTreeMap;
use std::sync::OnceLock;

use oxc_allocator::Allocator;
use oxc_ast::ast::{
    BindingIdentifier, BindingPattern, Declaration, ExportDeclaration, ExportFromDeclaration,
    ExportNamedDeclaration, ModuleExportName, Statement,
};
use oxc_parser::Parser;
use oxc_span::SourceType;

use crate::runtime::island_assets::RUNTIME_MODULES;
use crate::site::text::literal_text;

/// Runtime module file name for every exported runtime symbol.
pub(crate) type SymbolMap = BTreeMap<String, &'static str>;

static SYMBOLS: OnceLock<SymbolMap> = OnceLock::new();

/// Return the cached symbol-to-module map derived from the embedded modules.
pub(crate) fn symbol_map() -> &'static SymbolMap {
    SYMBOLS.get_or_init(build_symbol_map)
}

/// Build the symbol-to-module map from the embedded runtime modules.
pub(crate) fn build_symbol_map() -> SymbolMap {
    let mut map = SymbolMap::new();

    for (file, bytes) in RUNTIME_MODULES {
        if *file == "runtime.js" {
            continue;
        }

        let source = String::from_utf8_lossy(bytes);

        for name in collect_export_names(&source, SourceType::mjs()) {
            map.entry(name).or_insert(*file);
        }
    }

    map
}

/// Collect exported value names from a JavaScript or TypeScript module.
pub(crate) fn collect_export_names(source: &str, source_type: SourceType) -> Vec<String> {
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, source_type).parse();

    if !parsed.diagnostics.is_empty() {
        return Vec::new();
    }

    let mut names = Vec::new();

    for statement in &parsed.program.body {
        match statement {
            Statement::ExportDeclaration(export) => {
                collect_export_declaration(export, &mut names);
            }
            Statement::ExportNamedDeclaration(export) => {
                collect_export_specifiers(export, &mut names);
            }
            Statement::ExportFromDeclaration(export) => {
                collect_export_from_specifiers(export, &mut names);
            }
            _ => {}
        }
    }

    names
}

fn collect_export_declaration(export: &ExportDeclaration<'_>, names: &mut Vec<String>) {
    match &export.declaration {
        Declaration::VariableDeclaration(variables) => {
            for declarator in &variables.declarations {
                if let BindingPattern::BindingIdentifier(identifier) = &declarator.id {
                    names.push(identifier.name.to_string());
                }
            }
        }
        Declaration::FunctionDeclaration(function) => {
            collect_binding(function.id.as_ref(), names);
        }
        Declaration::ClassDeclaration(class) => {
            collect_binding(class.id.as_ref(), names);
        }
        _ => {}
    }
}

fn collect_export_specifiers(export: &ExportNamedDeclaration<'_>, names: &mut Vec<String>) {
    for specifier in &export.specifiers {
        names.push(module_export_name(&specifier.exported));
    }
}

fn collect_export_from_specifiers(export: &ExportFromDeclaration<'_>, names: &mut Vec<String>) {
    for specifier in &export.specifiers {
        names.push(module_export_name(&specifier.exported));
    }
}

fn collect_binding(identifier: Option<&BindingIdentifier<'_>>, names: &mut Vec<String>) {
    if let Some(identifier) = identifier {
        names.push(identifier.name.to_string());
    }
}

/// Extract the textual name from a module export name node.
pub(crate) fn module_export_name(name: &ModuleExportName<'_>) -> String {
    match name {
        ModuleExportName::IdentifierName(identifier) => identifier.name.to_string(),
        ModuleExportName::IdentifierReference(identifier) => identifier.name.to_string(),
        ModuleExportName::StringLiteral(literal) => literal_text(literal),
    }
}
