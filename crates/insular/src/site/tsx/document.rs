//! TSX page and layout document descriptors.
//!
//! Pages and layouts are lowered from exported `definePage` / `defineLayout`
//! descriptors. `document: true` marks a full-document output and prepends the
//! HTML doctype. Pages keep no state: interactive behavior belongs in an
//! island component.

use std::collections::BTreeMap;
use std::path::Path;

use oxc_allocator::Allocator;
use oxc_ast::ast::{Expression, ObjectPropertyKind, Program};
use oxc_parser::Parser;
use oxc_span::{GetSpan, SourceType};

use insular_core::{Diagnostic, Value};

use super::TsxError;
use super::TsxValue;
use super::manifest::{find_exported_call, property_key, unwrap_expression};
use super::resolution;
use super::template::{TemplateDescriptor, lower_descriptor_template, source_position};

/// Which module kind a TSX source path belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ModuleKind {
    Component,
    Page,
    Layout,
}

/// Page or layout document kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum DocumentKind {
    Page,
    Layout,
}

impl DocumentKind {
    pub(super) fn helper(self) -> &'static str {
        match self {
            Self::Page => "definePage",
            Self::Layout => "defineLayout",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Page => "page",
            Self::Layout => "layout",
        }
    }

    pub(super) fn template_descriptor(self) -> TemplateDescriptor {
        match self {
            Self::Page => TemplateDescriptor::Page,
            Self::Layout => TemplateDescriptor::Layout,
        }
    }

    fn supports_option(self, key: &str) -> bool {
        match self {
            Self::Page => matches!(key, "render" | "defaults" | "document"),
            Self::Layout => matches!(key, "render" | "document"),
        }
    }
}

/// A TSX page or layout lowered to an Insular template.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct LoweredDocument {
    /// Lowered Insular template with import links and optional doctype.
    pub(crate) template: String,

    /// Default page props declared by `definePage({ defaults })`.
    pub(crate) defaults: BTreeMap<String, Value>,

    /// Whether the descriptor marks a full document.
    pub(crate) document: bool,

    /// One-based line of the exported descriptor call in the TSX source.
    pub(crate) descriptor_line: usize,

    /// One-based column of the exported descriptor call in the TSX source.
    pub(crate) descriptor_column: usize,
}

impl LoweredDocument {
    /// Point a lowered-template diagnostic at the TSX descriptor source line.
    pub(crate) fn relocate_diagnostic(&self, display: &Path, diagnostic: Diagnostic) -> Diagnostic {
        if diagnostic.path != display {
            return diagnostic;
        }
        Diagnostic::new(
            display,
            self.descriptor_line,
            self.descriptor_column,
            diagnostic.message,
        )
    }
}

/// Classify a TSX source path by its site directory.
pub(crate) fn module_kind_for_path(path: &Path, site_root: Option<&Path>) -> ModuleKind {
    let relative = site_root
        .and_then(|root| path.strip_prefix(root).ok())
        .unwrap_or(path);

    for component in relative.components() {
        let segment = component.as_os_str().to_string_lossy();
        if segment == "pages" {
            return ModuleKind::Page;
        }
        if segment == "layouts" {
            return ModuleKind::Layout;
        }
        if segment == "components" {
            return ModuleKind::Component;
        }
    }

    ModuleKind::Component
}

/// Lower a TSX page source into its template, defaults, and document flag.
pub(crate) fn lower_page(
    source: &str,
    origin: &Path,
    display: &Path,
    site_root: &Path,
) -> Result<LoweredDocument, Vec<Diagnostic>> {
    lower_document(source, origin, display, site_root, DocumentKind::Page)
}

/// Lower a TSX layout source into its template and document flag.
pub(crate) fn lower_layout(
    source: &str,
    origin: &Path,
    display: &Path,
    site_root: &Path,
) -> Result<LoweredDocument, Vec<Diagnostic>> {
    lower_document(source, origin, display, site_root, DocumentKind::Layout)
}

/// Validate descriptor options and evaluate defaults for a document source.
///
/// Returns the collected diagnostics and the metadata when the descriptor was
/// found.
pub(super) fn inspect_descriptor(
    program: &Program<'_>,
    source: &str,
    origin: &Path,
    display: &Path,
    kind: DocumentKind,
) -> (Vec<Diagnostic>, Option<LoweredDocument>) {
    let helper = kind.helper();
    let mut diagnostics = Vec::new();
    let call = match find_exported_call(program, helper, true) {
        Ok(call) => call,
        Err(error) => {
            report_wrong_descriptor(program, source, display, kind, &mut diagnostics);
            if diagnostics.is_empty() {
                diagnostics.push(error_to_diagnostic(display, origin, source, &error, None));
            }
            return (diagnostics, None);
        }
    };
    let (descriptor_line, descriptor_column) = source_position(source, call.call_span as usize);
    let mut document = false;
    let mut defaults = BTreeMap::new();

    for property in &call.options.properties {
        let key = match property {
            ObjectPropertyKind::ObjectProperty(property) => property_key(&property.key),
            ObjectPropertyKind::MethodProperty(property) => property_key(&property.key),
            ObjectPropertyKind::SpreadProperty(spread) => {
                let (line, column) = source_position(source, spread.span.start as usize);
                diagnostics.push(Diagnostic::new(
                    display,
                    line,
                    column,
                    format!("{helper} options cannot use spread properties"),
                ));
                continue;
            }
        };
        let Some(key) = key else {
            let (line, column) = source_position(source, property.span().start as usize);
            diagnostics.push(Diagnostic::new(
                display,
                line,
                column,
                format!("{helper} option key is not supported"),
            ));
            continue;
        };
        if !kind.supports_option(&key) {
            let (line, column) = source_position(source, property.span().start as usize);
            diagnostics.push(Diagnostic::new(
                display,
                line,
                column,
                format!("{helper} does not support option `{key}`"),
            ));
            continue;
        }
        let ObjectPropertyKind::ObjectProperty(property) = property else {
            let (line, column) = source_position(source, property.span().start as usize);
            diagnostics.push(Diagnostic::new(
                display,
                line,
                column,
                format!("{helper} option `{key}` must be a plain property"),
            ));
            continue;
        };
        match key.as_str() {
            "document" => match unwrap_expression(&property.value) {
                Expression::BooleanLiteral(flag) => document = flag.value,
                _ => {
                    let (line, column) =
                        source_position(source, property.value.span().start as usize);
                    diagnostics.push(Diagnostic::new(
                        display,
                        line,
                        column,
                        format!("{helper} option `document` must be a boolean literal"),
                    ));
                }
            },
            "defaults" => collect_defaults(
                program,
                source,
                origin,
                display,
                helper,
                &property.value,
                &mut diagnostics,
                &mut defaults,
            ),
            _ => {}
        }
    }

    let metadata = LoweredDocument {
        template: String::new(),
        defaults,
        document,
        descriptor_line,
        descriptor_column,
    };
    (diagnostics, Some(metadata))
}

fn report_wrong_descriptor(
    program: &Program<'_>,
    source: &str,
    display: &Path,
    kind: DocumentKind,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let expected = kind.helper();
    for helper in ["defineComponent", "definePage", "defineLayout"] {
        if helper == expected {
            continue;
        }
        let Ok(call) = find_exported_call(program, helper, true) else {
            continue;
        };
        let (line, column) = source_position(source, call.call_span as usize);
        diagnostics.push(Diagnostic::new(
            display,
            line,
            column,
            format!(
                "must export {expected}(...) in a {} file, found {helper}(...)",
                kind.label()
            ),
        ));
        return;
    }
}

#[allow(clippy::too_many_arguments)]
fn collect_defaults(
    program: &Program<'_>,
    source: &str,
    origin: &Path,
    display: &Path,
    helper: &str,
    value: &Expression<'_>,
    diagnostics: &mut Vec<Diagnostic>,
    defaults: &mut BTreeMap<String, Value>,
) {
    let offset = value.span().start as usize;
    let evaluated = match super::eval::evaluate_value_expression(program, source, origin, value) {
        Ok(evaluated) => evaluated,
        Err(error) => {
            diagnostics.push(error_to_diagnostic(
                display,
                origin,
                source,
                &error,
                Some(offset),
            ));
            return;
        }
    };
    let TsxValue::Object(map) = evaluated else {
        let (line, column) = source_position(source, offset);
        diagnostics.push(Diagnostic::new(
            display,
            line,
            column,
            format!("{helper} option `defaults` must evaluate to an object"),
        ));
        return;
    };
    for (key, item) in map {
        if crate::runtime::props::RESERVED_PROPS.contains(&key.as_str()) {
            let (line, column) = source_position(source, offset);
            diagnostics.push(Diagnostic::new(
                display,
                line,
                column,
                format!("{helper} defaults must not define reserved prop `{key}`"),
            ));
            continue;
        }
        defaults.insert(key, item.to_template_value());
    }
}

fn lower_document(
    source: &str,
    origin: &Path,
    display: &Path,
    site_root: &Path,
    kind: DocumentKind,
) -> Result<LoweredDocument, Vec<Diagnostic>> {
    if let Err(error) = resolution::validate_module_graph(source, origin, site_root) {
        return Err(vec![error_to_diagnostic(
            display, origin, source, &error, None,
        )]);
    }
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, SourceType::tsx()).parse();
    let (mut diagnostics, meta) =
        inspect_descriptor(&parsed.program, source, origin, display, kind);
    let Some(mut meta) = meta else {
        return Err(diagnostics);
    };
    let fallback = (meta.descriptor_line, meta.descriptor_column);
    let template = match lower_descriptor_template(source, origin, kind.template_descriptor()) {
        Ok(template) => template,
        Err(error) => {
            diagnostics.push(error_to_diagnostic_with_fallback(
                display,
                origin,
                &error,
                Some(fallback),
            ));
            return Err(diagnostics);
        }
    };
    if !diagnostics.is_empty() {
        return Err(diagnostics);
    }
    meta.template = if meta.document {
        format!("<!doctype html>{template}")
    } else {
        template
    };
    Ok(meta)
}

/// Convert a TSX error into a located diagnostic using the source coordinate
/// embedded in the error message, falling back to the descriptor call.
pub(super) fn error_to_diagnostic_with_fallback(
    display: &Path,
    origin: &Path,
    error: &TsxError,
    fallback: Option<(usize, usize)>,
) -> Diagnostic {
    let mut message = error.to_string();
    let located = extract_location(&message, origin, display);
    let (line, column) = match located {
        Some((line, column)) => {
            for path in [origin, display] {
                let prefix = format!("{}:{line}:{column}: ", path.display());
                if let Some(position) = message.find(&prefix) {
                    message.replace_range(position..position + prefix.len(), "");
                    break;
                }
            }
            (line, column)
        }
        None => fallback.unwrap_or((1, 1)),
    };
    Diagnostic::new(display, line, column, message)
}

/// Convert a TSX error into a diagnostic, locating embedded coordinates and
/// falling back to the start of the source.
pub(crate) fn error_to_diagnostic(
    display: &Path,
    origin: &Path,
    source: &str,
    error: &TsxError,
    fallback_offset: Option<usize>,
) -> Diagnostic {
    let fallback = fallback_offset.map(|offset| source_position(source, offset));
    error_to_diagnostic_with_fallback(display, origin, error, fallback)
}

fn extract_location(message: &str, origin: &Path, display: &Path) -> Option<(usize, usize)> {
    for path in [origin, display] {
        let needle = format!("{}:", path.display());
        let Some(index) = message.find(&needle) else {
            continue;
        };
        let rest = &message[index + needle.len()..];
        let mut parts = rest.splitn(3, ':');
        let line = parts.next()?.parse::<usize>().ok()?;
        let column = parts.next()?.parse::<usize>().ok()?;
        return Some((line, column));
    }
    None
}
