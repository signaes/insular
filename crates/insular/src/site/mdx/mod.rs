//! MDX authoring and Markdown/MDX component interop.
//!
//! MDX documents (`.mdx`) are lowered to Insular templates using a
//! Rust-only parser: YAML frontmatter, leading ESM component imports, JSX
//! elements, `{expression}` interpolation, and markdown with the same
//! extensions as content pages. `.md` and `.mdx` files can also be imported as
//! components by HTML and TSX components through precompiled templates.

mod context;
mod expr;
mod imports;
mod jsx;
mod map;
mod mapping;
mod markdown_component;
mod scan;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use insular_core::template::analyze::Aliases;
use insular_core::{Diagnostic, PageAnalysis, Template, TemplateError, Value};

use self::context::LowerCtx;
use self::imports::extract_imports;
use self::map::MdxSourceMap;
use self::mapping::parse_component_mapping;

/// A lowered MDX document with its deterministic source map.
#[derive(Debug, Clone)]
pub struct LoweredMdx {
    /// Lowered Insular template HTML (imports plus body).
    pub template: String,

    /// Parsed YAML frontmatter keys.
    pub frontmatter: BTreeMap<String, Value>,

    /// Original markdown body without frontmatter.
    pub body_markdown: String,

    /// Number of source lines before the body.
    pub body_line_offset: usize,

    /// Characters before the body on the first body line.
    pub body_column_offset: usize,

    source_map: MdxSourceMap,
}

impl LoweredMdx {
    /// Map a lowered-template line and column to the MDX source position.
    pub fn map_position(&self, source: &str, line: usize, column: usize) -> (usize, usize) {
        self.source_map
            .map_position(&self.template, source, line, column)
    }

    /// Map a diagnostic produced by analyzing the lowered template back to
    /// the MDX source location when it points at this document.
    pub fn map_diagnostic(
        &self,
        source: &str,
        origin: &Path,
        diagnostic: Diagnostic,
    ) -> Diagnostic {
        if diagnostic.path != origin {
            return diagnostic;
        }
        let (line, column) = self.map_position(source, diagnostic.line, diagnostic.column);
        Diagnostic::new(origin, line, column, diagnostic.message)
    }
}

/// Lower an MDX source document into an Insular template.
pub fn lower(source: &str, path: &Path) -> Result<LoweredMdx, TemplateError> {
    lower_with_roots(source, path, None, None)
}

fn lower_with_roots(
    source: &str,
    path: &Path,
    components_root: Option<&Path>,
    content_root: Option<&Path>,
) -> Result<LoweredMdx, TemplateError> {
    let parsed = crate::runtime::markdown::parse(source, path).map_err(TemplateError::new)?;
    let body_base = source.len().saturating_sub(parsed.body_markdown.len());
    let mut diagnostics = Vec::new();
    let extracted = extract_imports(
        &parsed.body_markdown,
        body_base,
        source,
        path,
        components_root,
        content_root,
        &mut diagnostics,
    );
    let imported_tags = extracted.table.tags();
    let mapping = parse_component_mapping(
        &parsed.frontmatter,
        &imported_tags,
        true,
        path,
        &mut diagnostics,
    );
    let mut defaults = parsed.frontmatter.clone();
    defaults.remove("components");
    defaults.remove("layout");
    let mut ctx = LowerCtx::new(path, source, &extracted.table, &mapping, &defaults);
    ctx.diagnostics = diagnostics;
    let scanned = scan::scan_body(&extracted.blanked_body, body_base, &mut ctx);

    if !ctx.diagnostics.is_empty() {
        return Err(TemplateError {
            diagnostics: ctx.diagnostics,
        });
    }

    let (body_html, body_map) = scan::assemble_body(&scanned, source, &mapping);
    let links = extracted.table.link_lines();
    let mut template = links.clone();
    template.push_str(&body_html);
    let mut source_map = MdxSourceMap::new();
    let links_len = links.len();
    let import_offset = body_base + extracted.first_offset;

    if links_len > 0 {
        source_map.push(0, links_len, import_offset, import_offset);
    }
    source_map.append_offset(&body_map, links_len);

    Ok(LoweredMdx {
        template,
        frontmatter: parsed.frontmatter,
        body_markdown: parsed.body_markdown,
        body_line_offset: parsed.body_line_offset,
        body_column_offset: parsed.body_column_offset,
        source_map,
    })
}

/// Analyze an MDX document as a page body, mapping diagnostics to MDX lines.
pub fn analyze_body(
    source: &str,
    path: &Path,
    aliases: &Aliases,
) -> Result<MdxBody, TemplateError> {
    let lowered = lower_with_roots(
        source,
        path,
        aliases.components_root(),
        aliases.content_root(),
    )?;
    let page = match Template::parse_page_with_aliases(&lowered.template, path, aliases) {
        Ok(page) => page,
        Err(error) => {
            let diagnostics = error
                .diagnostics
                .into_iter()
                .map(|diagnostic| lowered.map_diagnostic(source, path, diagnostic))
                .collect();
            return Err(TemplateError { diagnostics });
        }
    };

    Ok(MdxBody {
        page,
        lowered,
        source: source.to_string(),
    })
}

/// A lowered MDX document analyzed as a page fragment.
#[derive(Debug)]
pub struct MdxBody {
    page: PageAnalysis,
    lowered: LoweredMdx,
    source: String,
}

impl MdxBody {
    /// The lowered MDX document.
    pub fn lowered(&self) -> &LoweredMdx {
        &self.lowered
    }

    /// The analyzed page template for the MDX body.
    pub fn template(&self) -> &Template {
        &self.page.template
    }

    /// Names of top-level named slot fillers in the MDX body.
    pub fn named_slot_names(&self) -> Vec<String> {
        self.page.named_slots.keys().cloned().collect()
    }

    /// Render a named slot filler from the MDX body.
    pub fn named_slot_nodes_with_context(
        &self,
        name: &str,
        props: &insular_core::Props,
        ctx: &insular_core::template::render::Context,
    ) -> Vec<mrk::Node> {
        self.page.named_slot_nodes_with_context(name, props, ctx)
    }

    /// Point a strict prop-check diagnostic at the prop's MDX line.
    pub fn relocate_prop_diagnostic(&self, diagnostic: Diagnostic) -> Diagnostic {
        let Some(name) = missing_prop_name(&diagnostic.message) else {
            return diagnostic;
        };
        let Some(offset) = find_identifier(&self.source, name) else {
            return diagnostic;
        };
        let (line, column) = crate::runtime::markdown::line_column_at(&self.source, offset);
        Diagnostic::new(diagnostic.path, line, column, diagnostic.message)
    }
}

/// Analyze an MDX document as a template (for editors and tests).
pub fn analyze(source: &str, path: &Path, aliases: &Aliases) -> Result<Template, TemplateError> {
    analyze_body(source, path, aliases).map(|body| body.template().clone())
}

/// Lower a `.md` or `.mdx` document into a component template string.
pub fn lower_component(source: &str, path: &Path) -> Result<String, TemplateError> {
    lower_component_with_roots(source, path, None, None)
}

/// Lower a component document using site components and content roots for
/// scoped imports.
pub(crate) fn lower_component_with_roots(
    source: &str,
    path: &Path,
    components_root: Option<&Path>,
    content_root: Option<&Path>,
) -> Result<String, TemplateError> {
    match path.extension().and_then(|ext| ext.to_str()) {
        Some("md") => markdown_component::lower_markdown_component(source, path),
        _ => lower_with_roots(source, path, components_root, content_root)
            .map(|lowered| lowered.template),
    }
}

/// Precompile site `.md`/`.mdx` files as component templates in `aliases`.
///
/// Every markdown document under `root` (excluding hidden directories and the
/// output directory) is registered under its canonical path; invalid files
/// yield diagnostics and are skipped.
pub fn precompile_components(
    root: &Path,
    aliases: Aliases,
    out_dir: &Path,
) -> (Aliases, Vec<Diagnostic>) {
    let mut files = Vec::new();
    collect_markdown_paths(root, out_dir, root, &mut files);
    let components_root = aliases.components_root().map(Path::to_path_buf);
    let content_root = aliases.content_root().map(Path::to_path_buf);
    let mut aliases = aliases;
    let mut diagnostics = Vec::new();

    for path in files {
        let source = match std::fs::read_to_string(&path) {
            Ok(source) => source,
            Err(error) => {
                diagnostics.push(Diagnostic::new(
                    relative_path(root, &path),
                    1,
                    1,
                    format!("cannot read markdown document: {error}"),
                ));
                continue;
            }
        };

        match lower_component_with_roots(
            &source,
            &path,
            components_root.as_deref(),
            content_root.as_deref(),
        ) {
            Ok(template) => {
                aliases = aliases.with_precompiled(path, template);
            }
            Err(error) => {
                diagnostics.extend(error.diagnostics.into_iter().map(|diagnostic| {
                    Diagnostic::new(
                        relative_path(root, &diagnostic.path),
                        diagnostic.line,
                        diagnostic.column,
                        diagnostic.message,
                    )
                }));
            }
        }
    }

    (aliases, diagnostics)
}

fn collect_markdown_paths(root: &Path, out_dir: &Path, dir: &Path, files: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut paths: Vec<PathBuf> = entries.flatten().map(|entry| entry.path()).collect();
    paths.sort();

    for path in paths {
        let hidden = path
            .file_name()
            .is_some_and(|name| name.to_string_lossy().starts_with('.'));
        if hidden {
            continue;
        }
        if path.is_dir() {
            if path == out_dir || path == root.join(".git") {
                continue;
            }
            collect_markdown_paths(root, out_dir, &path, files);
            continue;
        }
        if matches!(
            path.extension().and_then(|ext| ext.to_str()),
            Some("md" | "mdx")
        ) {
            files.push(path);
        }
    }
}

fn relative_path(root: &Path, path: &Path) -> PathBuf {
    path.strip_prefix(root).unwrap_or(path).to_path_buf()
}

fn missing_prop_name(message: &str) -> Option<&str> {
    message
        .strip_prefix("missing prop `")
        .and_then(|rest| rest.strip_suffix('`'))
}

fn find_identifier(text: &str, name: &str) -> Option<usize> {
    for (index, _) in text.match_indices(name) {
        let before_ok = text[..index]
            .chars()
            .next_back()
            .map(|ch| !is_identifier_char(ch))
            .unwrap_or(true);
        let after_ok = text[index + name.len()..]
            .chars()
            .next()
            .map(|ch| !is_identifier_char(ch))
            .unwrap_or(true);

        if before_ok && after_ok {
            return Some(index);
        }
    }
    None
}

fn is_identifier_char(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || ch == '_'
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
// Tests fail fast by panicking; production paths deny both lints.
mod tests;
