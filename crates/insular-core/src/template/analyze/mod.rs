//! Template analyzer: turns an `mrk-html` parse tree into an analyzed template
//! with resolved imports, validated directives, and classified tags.

mod analyzer;
mod bridge;
mod collect;
mod component;
mod directive;
mod element;
mod html_elements;
mod import;
mod import_file;
mod import_versioned;
mod literal;
mod manifest;
mod motion;
mod names;
mod page;
mod salt;
mod slot;
mod svg;
mod text;
mod versioned;

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::Diagnostic;
use crate::Value;
use crate::error::TemplateError;
use crate::template::ast::Template;
use crate::template::prop_schema::ComponentProps;

pub use self::names::{STANDARD_HTML_ELEMENTS, TagNameError, validate_tag_name};
pub use self::page::{PageAnalysis, analyze_page, analyze_page_with_aliases};

/// Resolved global aliases for component imports plus the site's components
/// and content roots.
///
/// Keys are the alias names used in `href` attributes; values are absolute
/// component paths resolved by the site loader. `components_root` is the
/// directory that `{{ components('...') }}` import paths resolve against and
/// `content_root` is the directory that `{{ content('...') }}` import paths
/// resolve against.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Aliases {
    aliases: BTreeMap<String, PathBuf>,
    components_root: Option<PathBuf>,
    content_root: Option<PathBuf>,
    precompiled: BTreeMap<PathBuf, String>,
    precompiled_states: BTreeMap<PathBuf, Value>,
    prop_schemas: BTreeMap<PathBuf, ComponentProps>,
}

impl Aliases {
    /// An empty alias table with no components root.
    pub fn new() -> Self {
        Self::default()
    }

    /// Add one alias name to a component path.
    pub fn insert(&mut self, name: impl Into<String>, path: impl Into<PathBuf>) {
        self.aliases.insert(name.into(), path.into());
    }

    /// The component path an alias name points at.
    pub fn get(&self, name: &str) -> Option<&PathBuf> {
        self.aliases.get(name)
    }

    /// Whether an alias name is declared.
    pub fn contains_key(&self, name: &str) -> bool {
        self.aliases.contains_key(name)
    }

    /// Number of declared aliases.
    pub fn len(&self) -> usize {
        self.aliases.len()
    }

    /// Whether no alias is declared.
    pub fn is_empty(&self) -> bool {
        self.aliases.is_empty()
    }

    /// Iterate the declared aliases in name order.
    pub fn iter(&self) -> impl Iterator<Item = (&String, &PathBuf)> {
        self.aliases.iter()
    }

    /// Set the site's components root: the directory `components('...')`
    /// import paths are relative to.
    pub fn with_components_root(mut self, root: impl Into<PathBuf>) -> Self {
        self.components_root = Some(root.into());
        self
    }

    /// The configured site components root, when one is set.
    pub fn components_root(&self) -> Option<&Path> {
        self.components_root.as_deref()
    }

    /// Set the site's content root: the directory `content('...')` import
    /// paths are relative to.
    pub fn with_content_root(mut self, root: impl Into<PathBuf>) -> Self {
        self.content_root = Some(root.into());
        self
    }

    /// The configured site content root, when one is set.
    pub fn content_root(&self) -> Option<&Path> {
        self.content_root.as_deref()
    }

    /// Register a precompiled HTML template for a non-HTML component source
    /// (for example a `.tsx` file lowered by the site compiler).
    pub fn with_precompiled(
        mut self,
        path: impl Into<PathBuf>,
        template: impl Into<String>,
    ) -> Self {
        let path = precompiled_key(path.into());
        self.precompiled.insert(path, template.into());
        self
    }

    /// Register the default initial `state` props for a precompiled component.
    pub fn with_precompiled_state(
        mut self,
        path: impl Into<PathBuf>,
        state: impl Into<Value>,
    ) -> Self {
        let path = precompiled_key(path.into());
        self.precompiled_states.insert(path, state.into());
        self
    }

    /// Return the precompiled template for a component source path, if any.
    pub fn precompiled(&self, path: &Path) -> Option<&str> {
        self.precompiled
            .get(path)
            .or_else(|| {
                std::fs::canonicalize(path)
                    .ok()
                    .and_then(|key| self.precompiled.get(&key))
            })
            .map(String::as_str)
    }

    /// Return the default initial state for a precompiled component, if any.
    pub fn precompiled_state(&self, path: &Path) -> Option<&Value> {
        self.precompiled_states.get(path).or_else(|| {
            std::fs::canonicalize(path)
                .ok()
                .and_then(|key| self.precompiled_states.get(&key))
        })
    }

    /// Register a sidecar-derived prop schema for a component path.
    pub fn with_prop_schema(mut self, path: impl Into<PathBuf>, schema: ComponentProps) -> Self {
        let path = precompiled_key(path.into());
        self.prop_schemas.insert(path, schema);
        self
    }

    /// Return the sidecar-derived prop schema for a component path, if any.
    pub fn prop_schema(&self, path: &Path) -> Option<&ComponentProps> {
        self.prop_schemas.get(path).or_else(|| {
            std::fs::canonicalize(path)
                .ok()
                .and_then(|key| self.prop_schemas.get(&key))
        })
    }

    /// Resolve the argument of `{{ components('...') }}`: an alias name wins,
    /// otherwise the path is taken relative to the components root.
    pub fn resolve_component(&self, path: &str) -> Option<PathBuf> {
        self.resolve_scoped(path, self.components_root.as_ref())
    }

    /// Resolve the argument of `{{ content('...') }}`: an alias name wins,
    /// otherwise the path is taken relative to the content root.
    pub fn resolve_content(&self, path: &str) -> Option<PathBuf> {
        self.resolve_scoped(path, self.content_root.as_ref())
    }

    fn resolve_scoped(&self, path: &str, root: Option<&PathBuf>) -> Option<PathBuf> {
        if let Some(aliased) = self.aliases.get(path) {
            return Some(aliased.clone());
        }

        let root = root?;
        Some(root.join(path))
    }
}

/// Resolve an alias table's canonical path key.
fn precompiled_key(path: PathBuf) -> PathBuf {
    std::fs::canonicalize(&path).unwrap_or(path)
}

/// Analyze a template source string.
pub fn analyze(source: &str, origin: &Path) -> Result<Template, TemplateError> {
    analyze_with_aliases(source, origin, &Aliases::new())
}

/// Analyze a template source string with global aliases.
pub fn analyze_with_aliases(
    source: &str,
    origin: &Path,
    aliases: &Aliases,
) -> Result<Template, TemplateError> {
    analyze_with_stack(source, origin, &mut import::ImportStack::new(), aliases)
}

fn analyze_with_stack(
    source: &str,
    origin: &Path,
    stack: &mut import::ImportStack,
    aliases: &Aliases,
) -> Result<Template, TemplateError> {
    analyze_component_source(source, origin, stack, aliases, None)
}

fn analyze_component_source(
    source: &str,
    origin: &Path,
    stack: &mut import::ImportStack,
    aliases: &Aliases,
    tag: Option<&str>,
) -> Result<Template, TemplateError> {
    if svg::is_svg_path(origin) {
        let fallback = origin
            .file_stem()
            .and_then(|stem| stem.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let tag = tag.unwrap_or(&fallback);
        return svg::analyze_svg_with_stack(source, origin, stack, aliases, tag);
    }

    let source_map = mrk_parse_html::SourceMap::new(source);
    let document = mrk_parse_html::parse_document(source).map_err(|err| {
        let span = err.span();
        let position = source_map.line_column(span.start());
        let (line, column) = (position.line, position.column);
        TemplateError::new(Diagnostic::new(origin, line, column, err.to_string()))
    })?;

    let mut analyzer = analyzer::Analyzer::new(source, origin, stack, aliases);
    analyzer.analyze_document(&document.nodes)?;

    if analyzer.diagnostics.is_empty() {
        Ok(analyzer.finish())
    } else {
        Err(TemplateError {
            diagnostics: analyzer.diagnostics,
        })
    }
}
