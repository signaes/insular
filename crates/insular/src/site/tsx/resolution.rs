//! Insular-only module-resolution boundary for TSX sources.
//!
//! Allowed specifiers are the `@insular/runtime` contract module and relative
//! imports that resolve inside the site root. Bare package specifiers,
//! `node_modules`, absolute/URL specifiers, unsupported extensions, and paths
//! escaping the site root are rejected with a located diagnostic.

use std::path::{Component, Path, PathBuf};

use oxc_allocator::Allocator;
use oxc_ast::ast::{
    ExportAllDeclaration, ExportNamedDeclaration, ImportDeclaration, Program, Statement,
};
use oxc_parser::Parser;
use oxc_span::SourceType;

use super::TsxError;

/// Runtime contract specifier allowed in Insular TSX modules.
pub(crate) const RUNTIME_SPECIFIER: &str = "@insular/runtime";

const ALLOWED_RELATIVE_EXTENSIONS: &[&str] =
    &["ts", "tsx", "json", "html", "svg", "md", "mdx", "js"];

const RESOLUTION_EXTENSIONS: &[&str] = &["tsx", "ts", "json", "html", "svg", "md", "mdx", "js"];

/// Classification of an accepted module specifier.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ImportClass {
    /// The `@insular/runtime` authoring contract.
    Runtime,
    /// A relative import inside the site.
    Relative,
}

/// A static import/export-from occurrence in a TSX source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ImportSite {
    /// Specifier text as written.
    pub(crate) specifier: String,
    /// Byte offset of the declaration in the source.
    pub(crate) offset: usize,
    /// Whether this is a type-only import/export.
    pub(crate) type_only: bool,
}

/// One located module-resolution finding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ImportFinding {
    /// One-based source line.
    pub(crate) line: usize,
    /// One-based source column.
    pub(crate) column: usize,
    /// Human-readable diagnostic.
    pub(crate) message: String,
}

/// Classify a module specifier under the Insular-only boundary.
pub(crate) fn classify_specifier(specifier: &str) -> Result<ImportClass, String> {
    if specifier == RUNTIME_SPECIFIER {
        return Ok(ImportClass::Runtime);
    }

    if !is_relative(specifier) {
        return Err(reject_non_relative(specifier));
    }

    if has_node_modules_segment(specifier) {
        return Err(format!(
            "`{specifier}` resolves inside node_modules; node_modules imports are not supported"
        ));
    }

    reject_unsupported_extension(specifier)?;
    Ok(ImportClass::Relative)
}

fn reject_non_relative(specifier: &str) -> String {
    if specifier.starts_with("@insular/") {
        return format!(
            "`{specifier}` is not supported: only the `{RUNTIME_SPECIFIER}` contract specifier is allowed"
        );
    }

    if specifier.contains("node_modules") {
        return format!("`{specifier}` imports from node_modules, which is not supported");
    }

    if is_absolute_or_url(specifier) {
        return format!(
            "`{specifier}` is not allowed: Insular TSX imports must be a relative path inside the site or `{RUNTIME_SPECIFIER}`"
        );
    }

    format!(
        "`{specifier}` is not allowed: Insular TSX imports must be a relative path inside the site or `{RUNTIME_SPECIFIER}` (bare package specifiers, node_modules and bundler-style package resolution are not supported)"
    )
}

fn reject_unsupported_extension(specifier: &str) -> Result<(), String> {
    let last = specifier.rsplit('/').next().unwrap_or(specifier);
    let Some(dot) = last.rfind('.') else {
        return Ok(());
    };
    let extension = &last[dot + 1..];
    if ALLOWED_RELATIVE_EXTENSIONS.contains(&extension) {
        return Ok(());
    }

    Err(format!(
        "`{specifier}` has unsupported module extension `.{extension}`: allowed relative imports are .ts, .tsx, .json, .html, .svg, .md, .mdx and .js"
    ))
}

fn is_relative(specifier: &str) -> bool {
    specifier.starts_with("./") || specifier.starts_with("../")
}

fn has_node_modules_segment(specifier: &str) -> bool {
    specifier
        .split('/')
        .any(|segment| segment.eq_ignore_ascii_case("node_modules"))
}

fn is_absolute_or_url(specifier: &str) -> bool {
    specifier.starts_with('/')
        || specifier.starts_with("file:")
        || specifier.starts_with("http:")
        || specifier.starts_with("https:")
        || specifier.starts_with("data:")
        || specifier.starts_with("node:")
        || specifier.starts_with("bun:")
}

/// Collect static import/export-from sites from a parsed program.
pub(crate) fn collect_import_sites(program: &Program<'_>) -> Vec<ImportSite> {
    let mut sites = Vec::new();
    for statement in &program.body {
        match statement {
            Statement::ImportDeclaration(import) => sites.push(import_site(import)),
            Statement::ExportNamedDeclaration(export) => {
                if let Some(site) = export_named_site(export) {
                    sites.push(site);
                }
            }
            Statement::ExportAllDeclaration(export) => sites.push(export_all_site(export)),
            _ => {}
        }
    }
    sites
}

fn import_site(import: &ImportDeclaration<'_>) -> ImportSite {
    ImportSite {
        specifier: import.source.value.to_string(),
        offset: import.span.start as usize,
        type_only: import.import_kind.is_type(),
    }
}

fn export_named_site(export: &ExportNamedDeclaration<'_>) -> Option<ImportSite> {
    let source = export.source.as_ref()?;
    Some(ImportSite {
        specifier: source.value.to_string(),
        offset: export.span.start as usize,
        type_only: export.export_kind.is_type(),
    })
}

fn export_all_site(export: &ExportAllDeclaration<'_>) -> ImportSite {
    ImportSite {
        specifier: export.source.value.to_string(),
        offset: export.span.start as usize,
        type_only: export.export_kind.is_type(),
    }
}

/// Validate module specifiers in a parsed TSX program.
pub(crate) fn check_program_imports(
    program: &Program<'_>,
    source: &str,
    importer: &Path,
    site_root: Option<&Path>,
) -> Vec<ImportFinding> {
    let sites = collect_import_sites(program);
    let mut findings = Vec::new();
    for site in sites {
        if let Some(message) = check_import_site(&site, importer, site_root) {
            let (line, column) = crate::runtime::markdown::line_column_at(source, site.offset);
            findings.push(ImportFinding {
                line,
                column,
                message,
            });
        }
    }
    findings
}

fn check_import_site(
    site: &ImportSite,
    importer: &Path,
    site_root: Option<&Path>,
) -> Option<String> {
    match classify_specifier(&site.specifier) {
        Ok(ImportClass::Runtime) => None,
        Ok(ImportClass::Relative) => {
            check_relative_site_import(&site.specifier, importer, site_root)
        }
        Err(message) => Some(message),
    }
}

fn check_relative_site_import(
    specifier: &str,
    importer: &Path,
    site_root: Option<&Path>,
) -> Option<String> {
    let root = site_root?;
    resolve_relative_import(importer, specifier, root).err()
}

/// Resolve a relative import inside `site_root`, rejecting escapes and missing
/// files. Returns the resolved file path.
pub(crate) fn resolve_relative_import(
    importer: &Path,
    specifier: &str,
    site_root: &Path,
) -> Result<PathBuf, String> {
    if has_node_modules_segment(specifier) {
        return Err(format!(
            "`{specifier}` resolves inside node_modules; node_modules imports are not supported"
        ));
    }

    let parent = importer.parent().unwrap_or(Path::new(""));
    let normalized = normalize_lexical(&parent.join(specifier));
    let normalized_root = normalize_lexical(site_root);
    if !normalized.starts_with(&normalized_root) {
        return Err(format!(
            "`{specifier}` resolves outside the site root `{}`; imports must stay inside the site",
            site_root.display()
        ));
    }

    if normalized.is_file() {
        return Ok(normalized);
    }

    let has_extension = normalized
        .extension()
        .is_some_and(|ext| ALLOWED_RELATIVE_EXTENSIONS.contains(&ext.to_str().unwrap_or("")));
    if !has_extension {
        for extension in RESOLUTION_EXTENSIONS {
            let candidate = normalized.with_extension(extension);
            if candidate.is_file() {
                return Ok(candidate);
            }
        }
    }

    Err(format!(
        "cannot resolve relative import `{specifier}` from `{}`",
        importer.display()
    ))
}

fn normalize_lexical(path: &Path) -> PathBuf {
    let mut normalized = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if !normalized.pop() {
                    normalized.push("..");
                }
            }
            other => normalized.push(other.as_os_str()),
        }
    }
    normalized
}

/// Parse `source` and reject any module specifier outside the Insular boundary.
pub(crate) fn validate_source_imports(
    source: &str,
    path: &Path,
    site_root: Option<&Path>,
) -> Result<(), TsxError> {
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, source_type(path)).parse();
    if !parsed.errors.is_empty() {
        return Err(TsxError::Parse(format_parse_errors(&parsed.errors)));
    }
    let findings = check_program_imports(&parsed.program, source, path, site_root);
    let Some(first) = findings.first() else {
        return Ok(());
    };
    Err(TsxError::Import(format!(
        "{}:{}:{}: {}",
        path.display(),
        first.line,
        first.column,
        first.message
    )))
}

fn source_type(path: &Path) -> SourceType {
    if path.extension().and_then(|ext| ext.to_str()) == Some("tsx") {
        SourceType::tsx()
    } else {
        SourceType::ts()
    }
}

/// Validate module specifiers for `source` and every relative `.ts`/`.tsx`/
/// `.js` helper reachable from it inside `site_root`.
pub(crate) fn validate_module_graph(
    source: &str,
    path: &Path,
    site_root: &Path,
) -> Result<(), TsxError> {
    let mut visited = std::collections::BTreeSet::new();
    validate_module_file(source, path, site_root, &mut visited)
}

fn validate_module_file(
    source: &str,
    path: &Path,
    site_root: &Path,
    visited: &mut std::collections::BTreeSet<PathBuf>,
) -> Result<(), TsxError> {
    validate_source_imports(source, path, Some(site_root))?;
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, source_type(path)).parse();
    let mut dependencies = std::collections::BTreeSet::new();
    for site in collect_import_sites(&parsed.program) {
        if classify_specifier(&site.specifier) != Ok(ImportClass::Relative) {
            continue;
        }
        let resolved =
            resolve_relative_import(path, &site.specifier, site_root).unwrap_or_default();
        dependencies.insert(resolved);
    }
    for dependency in dependencies {
        let extension = dependency.extension().and_then(|ext| ext.to_str());
        if !matches!(extension, Some("ts" | "tsx" | "js")) {
            continue;
        }
        let normalized = normalize_lexical(&dependency);
        if !visited.insert(normalized.clone()) {
            continue;
        }
        let source = std::fs::read_to_string(&normalized)
            .map_err(|error| TsxError::Io(format!("{}: {error}", normalized.display())))?;
        validate_module_file(&source, &normalized, site_root, visited)?;
    }
    Ok(())
}

fn format_parse_errors<T: std::fmt::Display>(errors: &[T]) -> String {
    errors
        .iter()
        .map(ToString::to_string)
        .collect::<Vec<_>>()
        .join("; ")
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
// Tests fail fast by panicking; production paths deny both lints.
mod tests;
