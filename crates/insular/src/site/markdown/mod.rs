//! Markdown parsing and rendering for content pages.
//!
//! Content pages live under `content/` as `.md` files with optional YAML
//! frontmatter. The parser lives in the `insular` crate so that
//! `insular-core` keeps its zero third-party dependency invariant.

use std::collections::BTreeMap;
use std::path::Path;

use insular_core::{Diagnostic, Value};
use mrk::{Attribute, AttributeType, Element, Node};
use pulldown_cmark::{Options, Parser};

mod parse;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
// Tests fail fast by panicking; production paths deny both lints.
mod tests;
mod to_markdown;
mod to_markdown_text;

pub use self::parse::{markdown_to_html, parse, rewrite_urls};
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
}
