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
mod names;
mod page;
mod salt;
mod slot;
mod text;
mod versioned;

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::Diagnostic;
use crate::error::TemplateError;
use crate::template::ast::Template;

pub use self::names::{STANDARD_HTML_ELEMENTS, TagNameError, validate_tag_name};
pub use self::page::{PageAnalysis, analyze_page, analyze_page_with_aliases};

/// Resolved global aliases for component imports.
///
/// Keys are the alias names used in `href` attributes; values are absolute
/// component paths resolved by the site loader.
pub type Aliases = BTreeMap<String, PathBuf>;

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
