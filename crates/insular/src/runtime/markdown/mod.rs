//! Markdown parsing and rendering for content pages.
//!
//! Content pages live under `content/` as `.md` files with optional YAML
//! frontmatter. The parser lives in the `insular` crate so that
//! `insular-core` keeps its zero third-party dependency invariant.

use std::collections::BTreeMap;
use std::path::Path;

use insular_core::template::analyze::Aliases;
use insular_core::{Diagnostic, Template, TemplateError, Value};
use mrk::{Attribute, AttributeType, Element, Node};

mod body;
mod parse;
mod source_map;
#[cfg(all(test, feature = "site"))]
#[allow(clippy::unwrap_used, clippy::expect_used)]
// Tests fail fast by panicking; production paths deny both lints.
mod tests;
mod to_markdown;
mod to_markdown_text;

pub(crate) use self::body::{MarkdownBody, parse_body};
#[cfg(feature = "site")]
pub(crate) use self::parse::markdown_to_html_with_map;
pub use self::parse::parse;
#[cfg(feature = "site")]
pub use self::parse::{markdown_to_html, rewrite_urls};
pub(crate) use self::source_map::{
    MarkdownSourceMap, SourceSegment, line_column_at, line_column_to_offset,
};
pub use self::to_markdown::mrk_nodes_to_markdown;

/// A parsed markdown content page.
#[derive(Debug, Clone)]
pub struct ParsedMarkdown {
    /// Parsed YAML frontmatter keys, or an empty map when absent.
    pub frontmatter: BTreeMap<String, Value>,

    /// Rendered HTML body.
    pub body_html: String,

    /// Original markdown body without frontmatter.
    pub body_markdown: String,

    /// Number of lines between the file start and the body start.
    pub body_line_offset: usize,

    /// Characters before the body start on the first body line.
    pub body_column_offset: usize,
}

/// Analyze a markdown content document as the site build does.
///
/// Parses the frontmatter and analyzes the rendered body as an Insular page
/// fragment with the given aliases, resolving component imports, directives
/// and slots. Diagnostics point at the markdown file's lines.
pub fn analyze(source: &str, path: &Path, aliases: &Aliases) -> Result<Template, TemplateError> {
    let parsed = parse(source, path).map_err(TemplateError::new)?;

    let body = parse_body(
        &parsed.body_markdown,
        parsed.body_line_offset,
        parsed.body_column_offset,
        path,
        path,
        aliases,
    )?;

    Ok(body.template().clone())
}
