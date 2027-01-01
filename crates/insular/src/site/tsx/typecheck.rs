//! Rust semantic type-check pass for the Insular TSX subset.
//!
//! Checks module resolution boundaries, `@insular/runtime` exports, `Props`,
//! state value/variant shapes and discriminant coverage, transition return
//! types, render component tags and child props, and render lowering. Findings
//! are collected in one pass as source-located diagnostics.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use oxc_allocator::Allocator;
use oxc_ast::ast::{
    Declaration, ImportDeclarationSpecifier, Program, Statement, TSSignature, TSType,
};
use oxc_parser::Parser;
use oxc_span::{GetSpan, SourceType};

use insular_core::Diagnostic;

mod checks;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
// Tests fail fast by panicking; production paths deny both lints.
mod tests;
mod types;

const RUNTIME_EXPORTS: &[&str] = &[
    "AfterEffect",
    "AnimationEndEffect",
    "BridgeCommand",
    "BroadcastEffect",
    "ChannelListener",
    "ComponentEventDeclaration",
    "ComponentEventSpec",
    "ComponentEvents",
    "ComponentTag",
    "Effect",
    "EmitEffect",
    "FocusEffect",
    "HistoryEffect",
    "LayoutContext",
    "LayoutDescriptor",
    "LayoutOptions",
    "LifecycleCleanup",
    "LifecycleContext",
    "LifecycleHooks",
    "LifecycleName",
    "Motion",
    "MotionPathDraw",
    "MotionPathFollow",
    "MotionProps",
    "MotionTransition",
    "MotionValues",
    "MotionVariants",
    "PageContext",
    "PageDescriptor",
    "PageOptions",
    "PageRender",
    "LayoutRender",
    "RequestEffect",
    "RequestEffectOptions",
    "ScrollIntoViewEffect",
    "StateSpec",
    "StorageEffect",
    "TransitionContext",
    "TransitionResult",
    "Transitions",
    "TsxComponent",
    "UpdatedLifecycleContext",
    "VNode",
    "after",
    "animationEnd",
    "broadcast",
    "defineComponent",
    "defineLayout",
    "definePage",
    "emitEvent",
    "fragment",
    "focusOn",
    "h",
    "historyPush",
    "historyReplace",
    "publish",
    "request",
    "scrollIntoView",
    "state",
    "storageRemove",
    "storageSet",
    "subscribe",
    "submitForm",
];

fn source_type(path: &Path) -> SourceType {
    if path.extension().and_then(|ext| ext.to_str()) == Some("tsx") {
        SourceType::tsx()
    } else {
        SourceType::ts()
    }
}

/// Semantic check mode: web component authoring or the email-safe TSX subset.
#[derive(Clone, Copy)]
pub(super) enum Mode<'a> {
    Component,
    Email { builtins: &'a [&'a str] },
}

/// Type-check one TSX source, returning every finding in stable source order.
///
/// The path selects the descriptor contract: files under `pages/` expect
/// `definePage`, files under `layouts/` expect `defineLayout`, and everything
/// else expects a `defineComponent` component.
pub fn typecheck_source(source: &str, path: &Path, site_root: Option<&Path>) -> Vec<Diagnostic> {
    match super::module_kind_for_path(path, site_root) {
        super::ModuleKind::Component => typecheck_component_source(source, path, path, site_root),
        super::ModuleKind::Page => {
            typecheck_document_source(source, path, path, site_root, super::DocumentKind::Page)
        }
        super::ModuleKind::Layout => {
            typecheck_document_source(source, path, path, site_root, super::DocumentKind::Layout)
        }
    }
}

/// Type-check one email TSX source in the email-safe subset.
pub(super) fn typecheck_email_source(
    source: &str,
    path: &Path,
    builtins: &[&str],
) -> Vec<Diagnostic> {
    let mode = Mode::Email { builtins };
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, source_type(path)).parse();
    if !parsed.diagnostics.is_empty() {
        return parse_diagnostics(&parsed.diagnostics, path);
    }
    let program = &parsed.program;
    let mut diagnostics = check_common(program, source, path, path, None, mode);
    match super::manifest::find_descriptor_for(program, "defineEmail") {
        Ok((_export, options)) => {
            let aliases = types::collect_aliases(program);
            checks::ComponentCheck {
                program,
                source,
                path,
                options,
                aliases: &aliases,
                site_root: None,
                mode,
            }
            .run(&mut diagnostics);
        }
        Err(error) => {
            push_unique(
                &mut diagnostics,
                Diagnostic::new(path, 1, 1, error.to_string()),
            );
        }
    }
    diagnostics
}

fn parse_diagnostics<T: std::fmt::Display>(errors: &[T], display: &Path) -> Vec<Diagnostic> {
    let message = errors
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join("; ");
    vec![Diagnostic::new(
        display,
        1,
        1,
        format!("TSX parse error: {message}"),
    )]
}

fn check_common(
    program: &Program<'_>,
    source: &str,
    origin: &Path,
    display: &Path,
    site_root: Option<&Path>,
    mode: Mode<'_>,
) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    if matches!(mode, Mode::Component) {
        for finding in super::resolution::check_program_imports(program, source, origin, site_root)
        {
            diagnostics.push(Diagnostic::new(
                display,
                finding.line,
                finding.column,
                finding.message,
            ));
        }
        diagnostics.extend(check_runtime_exports(program, source, display));
    }
    diagnostics.extend(check_props(program, source, display));
    diagnostics
}

fn typecheck_component_source(
    source: &str,
    origin: &Path,
    display: &Path,
    site_root: Option<&Path>,
) -> Vec<Diagnostic> {
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, source_type(origin)).parse();
    if !parsed.diagnostics.is_empty() {
        return parse_diagnostics(&parsed.diagnostics, display);
    }
    let program = &parsed.program;
    let mut diagnostics =
        check_common(program, source, origin, display, site_root, Mode::Component);
    match super::manifest::find_descriptor(program) {
        Ok((_export, options)) => {
            let aliases = types::collect_aliases(program);
            checks::ComponentCheck {
                program,
                source,
                path: origin,
                options,
                aliases: &aliases,
                site_root,
                mode: Mode::Component,
            }
            .run(&mut diagnostics);
        }
        Err(error) => {
            push_unique(
                &mut diagnostics,
                Diagnostic::new(display, 1, 1, error.to_string()),
            );
        }
    }
    if let Err(error) = super::template::lower_template(source, origin) {
        push_unique(
            &mut diagnostics,
            Diagnostic::new(display, 1, 1, error.to_string()),
        );
    }
    if let Err(error) = super::manifest::extract_manifest(source, origin) {
        push_unique(
            &mut diagnostics,
            Diagnostic::new(display, 1, 1, error.to_string()),
        );
    }
    diagnostics
}

/// Type-check a TSX page or layout source against its descriptor contract.
pub(crate) fn typecheck_document_source(
    source: &str,
    origin: &Path,
    display: &Path,
    site_root: Option<&Path>,
    kind: super::DocumentKind,
) -> Vec<Diagnostic> {
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, source_type(origin)).parse();
    if !parsed.diagnostics.is_empty() {
        return parse_diagnostics(&parsed.diagnostics, display);
    }
    let program = &parsed.program;
    let mut diagnostics =
        check_common(program, source, origin, display, site_root, Mode::Component);
    let (mut document_diagnostics, _) =
        super::document::inspect_descriptor(program, source, origin, display, kind);
    diagnostics.append(&mut document_diagnostics);
    let descriptor = super::manifest::find_exported_call(program, kind.helper(), true);
    if let Ok(call) = &descriptor {
        checks::RenderCheck {
            program,
            source,
            origin,
            display,
            options: call.options,
            site_root,
        }
        .run(Mode::Component, &mut diagnostics);
    }
    if let Err(error) =
        super::template::lower_descriptor_template(source, origin, kind.template_descriptor())
    {
        let fallback_offset = descriptor.ok().map(|call| call.call_span as usize);
        push_unique(
            &mut diagnostics,
            super::error_to_diagnostic(display, origin, source, &error, fallback_offset),
        );
    }
    diagnostics
}

/// Type-check every `.tsx` component under `components_root` against
/// `site_root`, collecting findings across all files.
pub fn typecheck_components(components_root: &Path, site_root: &Path) -> Vec<Diagnostic> {
    let mut paths = Vec::new();
    if let Err(error) = super::manifest::collect_tsx_paths(components_root, &mut paths) {
        return vec![Diagnostic::new(components_root, 1, 1, error.to_string())];
    }
    let mut diagnostics = Vec::new();
    let mut names: BTreeMap<String, PathBuf> = BTreeMap::new();
    for path in paths {
        let Ok(source) = std::fs::read_to_string(&path) else {
            diagnostics.push(Diagnostic::new(
                &path,
                1,
                1,
                format!("TSX io error: cannot read `{}`", path.display()),
            ));
            continue;
        };
        diagnostics.extend(typecheck_source(&source, &path, Some(site_root)));
        let Ok(manifest) = super::manifest::extract_manifest(&source, &path) else {
            continue;
        };
        if super::pipeline::is_versioned_tsx_source(components_root, &path) {
            continue;
        }
        if let Some(first) = names.get(&manifest.name) {
            diagnostics.push(Diagnostic::new(
                &path,
                1,
                1,
                format!(
                    "duplicate component name `{}` in {} (first declared in {})",
                    manifest.name,
                    path.display(),
                    first.display()
                ),
            ));
            continue;
        }
        names.insert(manifest.name, path);
    }
    diagnostics
}

fn check_runtime_exports(program: &Program<'_>, source: &str, path: &Path) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    for statement in &program.body {
        let Statement::ImportDeclaration(import) = statement else {
            continue;
        };
        if import.source.value != super::resolution::RUNTIME_SPECIFIER {
            continue;
        }
        let Some(specifiers) = &import.specifiers else {
            continue;
        };
        for item in specifiers {
            match item {
                ImportDeclarationSpecifier::ImportDefaultSpecifier(default) => {
                    let (line, column) = crate::runtime::markdown::line_column_at(
                        source,
                        default.span.start as usize,
                    );
                    diagnostics.push(Diagnostic::new(
                        path,
                        line,
                        column,
                        "default import from `@insular/runtime` is not supported; import named runtime helpers",
                    ));
                }
                ImportDeclarationSpecifier::ImportSpecifier(named) => {
                    let imported = named.imported.name().to_string();
                    if RUNTIME_EXPORTS.contains(&imported.as_str()) {
                        continue;
                    }
                    let (line, column) =
                        crate::runtime::markdown::line_column_at(source, named.span.start as usize);
                    diagnostics.push(Diagnostic::new(
                        path,
                        line,
                        column,
                        format!("`{imported}` is not exported from `@insular/runtime`"),
                    ));
                }
                ImportDeclarationSpecifier::ImportNamespaceSpecifier(_) => {}
            }
        }
    }
    diagnostics
}

fn check_props(program: &Program<'_>, source: &str, path: &Path) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    for statement in &program.body {
        let Statement::ExportDeclaration(export) = statement else {
            continue;
        };
        let Declaration::TSTypeAliasDeclaration(alias) = &export.declaration else {
            continue;
        };
        if alias.id.name != "Props" {
            continue;
        }
        let TSType::TSTypeLiteral(literal) = &alias.type_annotation else {
            let (line, column) =
                crate::runtime::markdown::line_column_at(source, alias.span.start as usize);
            diagnostics.push(Diagnostic::new(
                path,
                line,
                column,
                "Props must be an object type literal",
            ));
            break;
        };
        for member in &literal.members {
            let offset = member.span().start as usize;
            let TSSignature::TSPropertySignature(property) = member else {
                let (line, column) = crate::runtime::markdown::line_column_at(source, offset);
                diagnostics.push(Diagnostic::new(
                    path,
                    line,
                    column,
                    "unsupported prop signature",
                ));
                continue;
            };
            if super::manifest::property_key(&property.key).is_none() {
                let (line, column) = crate::runtime::markdown::line_column_at(source, offset);
                diagnostics.push(Diagnostic::new(path, line, column, "unsupported prop key"));
            }
        }
        break;
    }
    diagnostics
}

fn push_unique(diagnostics: &mut Vec<Diagnostic>, diagnostic: Diagnostic) {
    let core = strip_prefix(&diagnostic.message);
    let present = diagnostics.iter().any(|existing| {
        let existing_core = strip_prefix(&existing.message);
        existing_core == core || core.contains(existing_core) || existing_core.contains(core)
    });
    if !present {
        diagnostics.push(diagnostic);
    }
}

fn strip_prefix(message: &str) -> &str {
    message
        .trim_start_matches("TSX parse error: ")
        .trim_start_matches("TSX transform error: ")
        .trim_start_matches("TSX manifest error: ")
        .trim_start_matches("TSX template error: ")
        .trim_start_matches("TSX io error: ")
        .trim_start_matches("TSX import error: ")
        .trim_start_matches("TSX eval error: ")
}
