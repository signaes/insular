//! Analyzed markdown or MDX content bodies shared by rendering and checks.

use std::path::Path;

use insular_core::template::analyze::Aliases;
use insular_core::template::render::Context;
use insular_core::{Diagnostic, Props, Template, TemplateError};

use crate::site::markdown::{self, MarkdownBody, ParsedMarkdown};
use crate::site::mdx;

/// Whether a content path uses the MDX authoring format.
pub(crate) fn is_mdx_path(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("mdx"))
}

/// An analyzed markdown or MDX body.
pub(crate) enum ContentBody {
    /// A `.md` body analyzed after markdown HTML rendering.
    Markdown(MarkdownBody),

    /// A `.mdx` body lowered and analyzed as a page fragment.
    Mdx(mdx::MdxBody),
}

impl ContentBody {
    /// The analyzed page template for the content body.
    pub(crate) fn template(&self) -> &Template {
        match self {
            Self::Markdown(body) => body.template(),
            Self::Mdx(body) => body.template(),
        }
    }

    /// Names of top-level named slot fillers in the body.
    pub(crate) fn named_slot_names(&self) -> Vec<String> {
        match self {
            Self::Markdown(body) => body.named_slot_names(),
            Self::Mdx(body) => body.named_slot_names(),
        }
    }

    /// Render a named slot filler from the body.
    pub(crate) fn named_slot_nodes_with_context(
        &self,
        name: &str,
        props: &Props,
        ctx: &Context,
    ) -> Vec<mrk::Node> {
        match self {
            Self::Markdown(body) => body.named_slot_nodes_with_context(name, props, ctx),
            Self::Mdx(body) => body.named_slot_nodes_with_context(name, props, ctx),
        }
    }

    /// Point a strict prop-check diagnostic at the source line.
    pub(crate) fn relocate_prop_diagnostic(&self, diagnostic: Diagnostic) -> Diagnostic {
        match self {
            Self::Markdown(body) => body.relocate_prop_diagnostic(diagnostic),
            Self::Mdx(body) => body.relocate_prop_diagnostic(diagnostic),
        }
    }
}

/// Analyze a content document as its markdown or MDX body.
///
/// `rewritten_body` replaces the markdown body for analysis while keeping the
/// original frontmatter prefix, so URL rewrites preserve line offsets.
pub(crate) fn analyze_content_body(
    original_source: &str,
    rewritten_body: &str,
    parsed: &ParsedMarkdown,
    origin: &Path,
    display_path: &Path,
    aliases: &Aliases,
) -> Result<ContentBody, TemplateError> {
    if is_mdx_path(origin) {
        let prefix_len = original_source
            .len()
            .saturating_sub(parsed.body_markdown.len());
        let mut analysis_source = String::with_capacity(prefix_len + rewritten_body.len());
        analysis_source.push_str(&original_source[..prefix_len]);
        analysis_source.push_str(rewritten_body);
        return mdx::analyze_body(&analysis_source, origin, aliases).map(ContentBody::Mdx);
    }

    markdown::parse_body(
        rewritten_body,
        parsed.body_line_offset,
        parsed.body_column_offset,
        origin,
        display_path,
        aliases,
    )
    .map(ContentBody::Markdown)
}
