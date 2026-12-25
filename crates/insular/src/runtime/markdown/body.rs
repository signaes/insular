//! Markdown body component analysis and diagnostic location mapping.

use super::*;

use insular_core::template::analyze::Aliases;
use insular_core::{PageAnalysis, Template, TemplateError};

#[derive(Debug, Clone, Copy)]
struct BodyOffsets {
    line: usize,
    column: usize,
}

/// A markdown body analyzed as an Insular page fragment.
#[derive(Debug)]
pub(crate) struct MarkdownBody {
    page: PageAnalysis,
    offsets: BodyOffsets,
    body_markdown: String,
}

impl MarkdownBody {
    /// The analyzed page template for the markdown body.
    pub(crate) fn template(&self) -> &Template {
        &self.page.template
    }

    /// Names of top-level named slot fillers in the markdown body.
    pub(crate) fn named_slot_names(&self) -> Vec<String> {
        self.page.named_slots.keys().cloned().collect()
    }

    /// Render a named slot filler from the markdown body.
    pub(crate) fn named_slot_nodes_with_context(
        &self,
        name: &str,
        props: &insular_core::Props,
        ctx: &insular_core::template::render::Context,
    ) -> Vec<mrk::Node> {
        self.page.named_slot_nodes_with_context(name, props, ctx)
    }

    /// Point a strict prop-check diagnostic at the prop's markdown line.
    pub(crate) fn relocate_prop_diagnostic(&self, diagnostic: Diagnostic) -> Diagnostic {
        let Some(name) = missing_prop_name(&diagnostic.message) else {
            return diagnostic;
        };

        let Some((line, column)) = self.locate_name(name) else {
            return diagnostic;
        };

        Diagnostic::new(diagnostic.path, line, column, diagnostic.message)
    }

    fn locate_name(&self, name: &str) -> Option<(usize, usize)> {
        let offset = find_interpolation_identifier(&self.body_markdown, name)
            .or_else(|| find_identifier(&self.body_markdown, name))?;
        let (body_line, body_column) = line_column_at(&self.body_markdown, offset);
        let line = body_line + self.offsets.line;
        let column = if body_line == 1 {
            body_column + self.offsets.column
        } else {
            body_column
        };

        Some((line, column))
    }
}

/// Analyze a markdown body after HTML rendering, with component resolution.
#[cfg(feature = "site")]
pub(crate) fn parse_body(
    body_markdown: &str,
    body_line_offset: usize,
    body_column_offset: usize,
    origin: &Path,
    display_path: &Path,
    aliases: &Aliases,
) -> Result<MarkdownBody, TemplateError> {
    let offsets = BodyOffsets {
        line: body_line_offset,
        column: body_column_offset,
    };
    let (html, source_map) = markdown_to_html_with_map(body_markdown);

    if let Err(err) = mrk_parse_html::parse_fragment(&html) {
        let (line, column) = map_body_position(
            &source_map,
            &html,
            body_markdown,
            err.span().start(),
            offsets,
        );
        return Err(TemplateError::new(Diagnostic::new(
            display_path,
            line,
            column,
            markdown_html_error_message(&err),
        )));
    }

    let page = match Template::parse_page_with_aliases(&html, origin, aliases) {
        Ok(page) => page,
        Err(err) => {
            let diagnostics = err
                .diagnostics
                .into_iter()
                .map(|diagnostic| {
                    remap_body_diagnostic(
                        diagnostic,
                        origin,
                        display_path,
                        &html,
                        body_markdown,
                        &source_map,
                        offsets,
                    )
                })
                .collect();
            return Err(TemplateError { diagnostics });
        }
    };

    Ok(MarkdownBody {
        page,
        offsets,
        body_markdown: body_markdown.to_string(),
    })
}

#[cfg(not(feature = "site"))]
pub(crate) fn parse_body(
    _body_markdown: &str,
    _body_line_offset: usize,
    _body_column_offset: usize,
    _origin: &Path,
    display_path: &Path,
    _aliases: &Aliases,
) -> Result<MarkdownBody, TemplateError> {
    Err(TemplateError::new(Diagnostic::new(
        display_path,
        1,
        1,
        "markdown parsing requires the `site` feature",
    )))
}

#[cfg(feature = "site")]
fn markdown_html_error_message(err: &mrk_parse_html::ParseErrors) -> String {
    let base = format!("markdown HTML error: {err}");
    let has_mismatched_end_tag = err.errors().iter().any(|error| {
        matches!(
            error.kind,
            mrk_parse_html::ParseErrorKind::MismatchedEndTag { .. }
        )
    });

    if has_mismatched_end_tag {
        format!(
            "{base} (raw HTML component tags must be balanced and form a complete HTML block with the opening tag on one line)"
        )
    } else {
        base
    }
}

#[cfg(feature = "site")]
fn remap_body_diagnostic(
    diagnostic: Diagnostic,
    origin: &Path,
    display_path: &Path,
    html: &str,
    markdown: &str,
    source_map: &MarkdownSourceMap,
    offsets: BodyOffsets,
) -> Diagnostic {
    if diagnostic.path != origin {
        return diagnostic;
    }

    let html_offset = line_column_to_offset(html, diagnostic.line, diagnostic.column);
    let (line, column) = map_body_position(source_map, html, markdown, html_offset, offsets);
    let message = if diagnostic.message.starts_with("cannot read import `") {
        format!("unknown component: {}", diagnostic.message)
    } else {
        diagnostic.message
    };

    Diagnostic::new(display_path, line, column, message)
}

#[cfg(feature = "site")]
fn map_body_position(
    source_map: &MarkdownSourceMap,
    html: &str,
    markdown: &str,
    html_offset: usize,
    offsets: BodyOffsets,
) -> (usize, usize) {
    let (body_line, body_column) = source_map.map_position(html, markdown, html_offset);
    let line = body_line + offsets.line;
    let column = if body_line == 1 {
        body_column + offsets.column
    } else {
        body_column
    };
    (line, column)
}

fn missing_prop_name(message: &str) -> Option<&str> {
    message
        .strip_prefix("missing prop `")
        .and_then(|rest| rest.strip_suffix('`'))
}

fn find_interpolation_identifier(text: &str, name: &str) -> Option<usize> {
    let mut rest = text;
    let mut base = 0;

    while let Some(open) = rest.find("{{") {
        let after_open = &rest[open + 2..];

        let close = after_open.find("}}")?;

        let expression = &after_open[..close];

        if let Some(index) = find_identifier(expression, name) {
            return Some(base + open + 2 + index);
        }

        let consumed = open + 2 + close + 2;
        base += consumed;
        rest = &rest[consumed..];
    }

    None
}

pub(super) fn find_identifier(text: &str, name: &str) -> Option<usize> {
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
