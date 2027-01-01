//! MDX ESM import parsing and component resolution.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::Path;

use insular_core::Diagnostic;
use oxc_allocator::Allocator;
use oxc_ast::ast::{ImportDeclarationSpecifier, Statement};
use oxc_parser::Parser;
use oxc_span::SourceType;

use super::mapping::escape_attribute;
use crate::runtime::markdown::line_column_at;
use crate::site::text::literal_text;
use crate::site::tsx::{PropSpec, TsxError, extract_manifest};

const COMPONENTS_SPECIFIER_PREFIX: &str = "@insular/components/";
const CONTENT_SPECIFIER_PREFIX: &str = "@insular/content/";

/// Resolved information about one imported MDX component binding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ImportInfo {
    pub(crate) tag: String,
    pub(crate) href: String,
    pub(crate) props: Option<Vec<PropSpec>>,
}

/// Component bindings imported by an MDX document.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct ImportTable {
    pub(crate) by_local: BTreeMap<String, ImportInfo>,
    pub(crate) links: BTreeSet<(String, String)>,
}

impl ImportTable {
    /// All imported component tags.
    pub(crate) fn tags(&self) -> BTreeSet<String> {
        self.by_local
            .values()
            .map(|info| info.tag.clone())
            .collect()
    }

    /// Render the deterministic import link lines for the lowered template.
    pub(crate) fn link_lines(&self) -> String {
        let mut output = String::new();

        for (href, tag) in &self.links {
            let _ = writeln!(
                output,
                "<link rel=\"insular-import\" href=\"{}\" as=\"{}\" />",
                escape_attribute(href),
                escape_attribute(tag)
            );
        }
        output
    }
}

/// Imports extracted from a body and the body with import lines blanked out.
pub(crate) struct ExtractedImports {
    pub(crate) table: ImportTable,
    pub(crate) blanked_body: String,
    pub(crate) first_offset: usize,
}

/// Parse leading MDX import statements, resolve them, and blank their lines.
pub(crate) fn extract_imports(
    body: &str,
    body_base: usize,
    source: &str,
    path: &Path,
    components_root: Option<&Path>,
    content_root: Option<&Path>,
    diagnostics: &mut Vec<Diagnostic>,
) -> ExtractedImports {
    let mut table = ImportTable::default();
    let mut blanked = body.as_bytes().to_vec();
    let mut cursor = 0;
    let mut first_offset: Option<usize> = None;

    while cursor < body.len() {
        let Some(statement_start) = next_statement_start(body, cursor) else {
            break;
        };
        let line_end = line_end_offset(body, statement_start);
        let line = &body[statement_start..line_end];

        if line.starts_with("import ") || line.starts_with("import\t") {
            let Some((statement_end, statement)) = collect_import_statement(
                body,
                statement_start,
                path,
                source,
                body_base,
                diagnostics,
            ) else {
                cursor = line_end;
                continue;
            };
            if first_offset.is_none() {
                first_offset = Some(statement_start);
            }
            blank_range(&mut blanked, statement_start, statement_end);
            let ctx = ImportContext {
                path,
                source,
                body_base,
                components_root,
                content_root,
            };
            resolve_import_statement(&statement, statement_start, &ctx, &mut table, diagnostics);
            cursor = statement_end;
            continue;
        }

        if line.starts_with("export ") {
            let (line_number, column) = line_column_at(source, body_base + statement_start);
            diagnostics.push(Diagnostic::new(
                path,
                line_number,
                column,
                "unsupported MDX export statement",
            ));
            cursor = line_end;
            continue;
        }

        break;
    }

    ExtractedImports {
        table,
        blanked_body: String::from_utf8(blanked).unwrap_or_default(),
        first_offset: first_offset.unwrap_or(0),
    }
}

fn next_statement_start(body: &str, cursor: usize) -> Option<usize> {
    let mut index = cursor;

    while index < body.len() {
        let line_end = line_end_offset(body, index);
        let line = &body[index..line_end];

        if !line.trim().is_empty() {
            return Some(index + leading_spaces(line));
        }
        index = (line_end + 1).min(body.len());
    }

    None
}

fn leading_spaces(line: &str) -> usize {
    line.bytes()
        .take_while(|byte| *byte == b' ' || *byte == b'\t')
        .count()
}

fn line_end_offset(body: &str, start: usize) -> usize {
    body[start..]
        .find('\n')
        .map(|offset| start + offset)
        .unwrap_or(body.len())
}

fn collect_import_statement(
    body: &str,
    start: usize,
    path: &Path,
    source: &str,
    body_base: usize,
    diagnostics: &mut Vec<Diagnostic>,
) -> Option<(usize, String)> {
    let mut end = line_end_offset(body, start);

    loop {
        let candidate = &body[start..end];

        if let Some(statement) = parse_import_statement(candidate) {
            return Some((end, statement));
        }
        if end >= body.len() {
            break;
        }

        let next_start = end + 1;

        if next_start >= body.len() {
            break;
        }
        let next_end = line_end_offset(body, next_start);

        if !looks_like_continuation(candidate, &body[next_start..next_end]) {
            break;
        }
        end = next_end;
    }

    let (line_number, column) = line_column_at(source, body_base + start);
    diagnostics.push(Diagnostic::new(
        path,
        line_number,
        column,
        "invalid MDX import statement",
    ));
    None
}

fn looks_like_continuation(candidate: &str, next_line: &str) -> bool {
    let trimmed = next_line.trim_start();

    looks_incomplete(candidate)
        || trimmed.starts_with("from ")
        || trimmed.starts_with('}')
        || trimmed.starts_with(',')
        || trimmed.starts_with('{')
        || trimmed.starts_with("* as ")
}

fn looks_incomplete(statement: &str) -> bool {
    let opens = statement.matches('{').count();
    let closes = statement.matches('}').count();
    let double_quotes = statement.matches('"').count();
    let single_quotes = statement.matches('\'').count();

    opens > closes || double_quotes % 2 == 1 || single_quotes % 2 == 1
}

fn parse_import_statement(source: &str) -> Option<String> {
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, SourceType::tsx()).parse();

    if !parsed.diagnostics.is_empty() || parsed.program.body.len() != 1 {
        return None;
    }
    let Statement::ImportDeclaration(_) = &parsed.program.body[0] else {
        return None;
    };
    Some(source.to_string())
}

fn blank_range(blanked: &mut [u8], start: usize, end: usize) {
    for byte in &mut blanked[start..end] {
        if *byte != b'\n' {
            *byte = b' ';
        }
    }
}

struct ImportContext<'a> {
    path: &'a Path,
    source: &'a str,
    body_base: usize,
    components_root: Option<&'a Path>,
    content_root: Option<&'a Path>,
}

fn resolve_import_statement(
    statement: &str,
    statement_offset: usize,
    ctx: &ImportContext<'_>,
    table: &mut ImportTable,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, statement, SourceType::tsx()).parse();
    let Some(Statement::ImportDeclaration(import)) = parsed.program.body.first() else {
        return;
    };
    let specifier = literal_text(&import.source);
    let diag_offset = ctx.body_base + statement_offset;

    if import.import_kind.is_type() {
        let (line, column) = line_column_at(ctx.source, diag_offset);
        diagnostics.push(Diagnostic::new(
            ctx.path,
            line,
            column,
            "type-only MDX imports are not supported",
        ));
        return;
    }
    let (href, resolved, content_import) = if let Some(rest) =
        specifier.strip_prefix(COMPONENTS_SPECIFIER_PREFIX)
    {
        if !is_safe_scoped_path(rest) {
            push_at(
                diagnostics,
                ctx.path,
                ctx.source,
                diag_offset,
                format!(
                    "invalid MDX component import `{specifier}`: path must stay inside the components root"
                ),
            );
            return;
        }
        let Some(root) = ctx.components_root else {
            push_at(
                diagnostics,
                ctx.path,
                ctx.source,
                diag_offset,
                format!("unknown component import `{specifier}`: no components root is configured"),
            );
            return;
        };
        let resolved = root.join(rest);
        let href = format!("{{{{ components('{rest}') }}}}");
        (href, resolved, false)
    } else if let Some(rest) = specifier.strip_prefix(CONTENT_SPECIFIER_PREFIX) {
        if !is_safe_scoped_path(rest) {
            push_at(
                diagnostics,
                ctx.path,
                ctx.source,
                diag_offset,
                format!(
                    "invalid MDX content import `{specifier}`: path must stay inside the content root"
                ),
            );
            return;
        }
        let Some(root) = ctx.content_root else {
            push_at(
                diagnostics,
                ctx.path,
                ctx.source,
                diag_offset,
                format!("unknown content import `{specifier}`: no content root is configured"),
            );
            return;
        };
        let resolved = root.join(rest);
        let href = format!("{{{{ content('{rest}') }}}}");
        (href, resolved, true)
    } else if specifier.starts_with("./") || specifier.starts_with("../") {
        let resolved = ctx.path.parent().unwrap_or(Path::new("")).join(&specifier);
        (specifier.clone(), resolved, false)
    } else {
        push_at(
            diagnostics,
            ctx.path,
            ctx.source,
            diag_offset,
            format!(
                "MDX imports must be relative paths, `@insular/components/...`, or `@insular/content/...`: `{specifier}`"
            ),
        );
        return;
    };

    let Some(extension) = resolved.extension().and_then(|ext| ext.to_str()) else {
        push_at(
            diagnostics,
            ctx.path,
            ctx.source,
            diag_offset,
            unknown_import_message(content_import, &specifier),
        );
        return;
    };

    if content_import && !matches!(extension, "md" | "mdx") {
        push_at(
            diagnostics,
            ctx.path,
            ctx.source,
            diag_offset,
            format!(
                "unsupported MDX content import `{specifier}`: only .md and .mdx documents are supported"
            ),
        );
        return;
    }

    let info = match extension {
        "html" | "svg" | "md" | "mdx" => {
            if !resolved.is_file() {
                push_at(
                    diagnostics,
                    ctx.path,
                    ctx.source,
                    diag_offset,
                    unknown_import_message(content_import, &specifier),
                );
                return;
            }
            let stem = resolved
                .file_stem()
                .and_then(|stem| stem.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            ImportInfo {
                tag: stem,
                href: href.clone(),
                props: None,
            }
        }
        "tsx" => {
            match tsx_import_info(
                &resolved,
                &href,
                &specifier,
                diagnostics,
                ctx.path,
                ctx.source,
                diag_offset,
            ) {
                Some(info) => info,
                None => return,
            }
        }
        _ => {
            push_at(
                diagnostics,
                ctx.path,
                ctx.source,
                diag_offset,
                format!("unsupported MDX import `{specifier}`"),
            );
            return;
        }
    };

    let Some(specifiers) = &import.specifiers else {
        return;
    };
    let markdown_file = matches!(extension, "md" | "mdx");

    for item in specifiers {
        let local = match item {
            ImportDeclarationSpecifier::ImportDefaultSpecifier(default) => {
                default.local.name.to_string()
            }
            ImportDeclarationSpecifier::ImportNamespaceSpecifier(namespace) => {
                namespace.local.name.to_string()
            }
            ImportDeclarationSpecifier::ImportSpecifier(named) => {
                if !matches!(extension, "tsx") {
                    push_at(
                        diagnostics,
                        ctx.path,
                        ctx.source,
                        diag_offset,
                        format!(
                            "named imports are only supported for .tsx components: `{specifier}`"
                        ),
                    );
                    continue;
                }
                named.local.name.to_string()
            }
        };

        if table.by_local.contains_key(&local) {
            push_at(
                diagnostics,
                ctx.path,
                ctx.source,
                diag_offset,
                format!("duplicate MDX import binding `{local}`"),
            );
            continue;
        }
        let mut entry = info.clone();
        if markdown_file {
            entry.tag = local.to_ascii_lowercase();
        }
        table.links.insert((entry.href.clone(), entry.tag.clone()));
        table.by_local.insert(local, entry);
    }
}

fn tsx_import_info(
    resolved: &Path,
    href: &str,
    specifier: &str,
    diagnostics: &mut Vec<Diagnostic>,
    path: &Path,
    source: &str,
    diag_offset: usize,
) -> Option<ImportInfo> {
    let Ok(source_text) = std::fs::read_to_string(resolved) else {
        push_at(
            diagnostics,
            path,
            source,
            diag_offset,
            format!("unknown component import `{specifier}`"),
        );
        return None;
    };
    match extract_manifest(&source_text, resolved) {
        Ok(manifest) => Some(ImportInfo {
            tag: manifest.name,
            href: href.to_string(),
            props: Some(manifest.props),
        }),
        Err(error) => {
            let message = match error {
                TsxError::Manifest(message) => message,
                other => other.to_string(),
            };
            push_at(
                diagnostics,
                path,
                source,
                diag_offset,
                format!("invalid TSX component import `{specifier}`: {message}"),
            );
            None
        }
    }
}

fn is_safe_scoped_path(rest: &str) -> bool {
    !rest.is_empty()
        && !rest.starts_with('/')
        && !rest.contains('\\')
        && !rest.contains('\'')
        && !rest.contains('"')
        && !rest.contains('{')
        && !rest.contains('}')
        && !rest.chars().any(char::is_control)
        && !rest
            .split('/')
            .any(|segment| segment.is_empty() || segment == "." || segment == "..")
}

fn unknown_import_message(content_import: bool, specifier: &str) -> String {
    let kind = if content_import {
        "content"
    } else {
        "component"
    };
    format!("unknown {kind} import `{specifier}`")
}

fn push_at(
    diagnostics: &mut Vec<Diagnostic>,
    path: &Path,
    source: &str,
    offset: usize,
    message: impl Into<String>,
) {
    let (line, column) = line_column_at(source, offset);
    diagnostics.push(Diagnostic::new(path, line, column, message.into()));
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_import_statement_ignores_non_import_statements() {
        let mut table = ImportTable::default();
        let mut diagnostics = Vec::new();
        let ctx = ImportContext {
            path: Path::new("page.mdx"),
            source: "const x = 1;",
            body_base: 0,
            components_root: None,
            content_root: None,
        };
        resolve_import_statement("const x = 1;", 0, &ctx, &mut table, &mut diagnostics);
        assert!(table.by_local.is_empty());
        assert!(diagnostics.is_empty());
    }
}
