//! Lowering `.md` documents into component templates for Insular interop.

use std::collections::BTreeSet;

use insular_core::{Diagnostic, TemplateError};

use super::mapping::{parse_component_mapping, rewrite_mapped_tags};

/// Lower a markdown file imported as a component into template HTML.
///
/// The markdown body keeps the existing markdown component syntax (raw HTML
/// imports, component tags, `{{ expression }}` interpolation, `<slot>`);
/// frontmatter `components` mapping rewrites markdown element tags.
pub(crate) fn lower_markdown_component(
    source: &str,
    path: &std::path::Path,
) -> Result<String, TemplateError> {
    let parsed = crate::runtime::markdown::parse(source, path).map_err(TemplateError::new)?;
    let mut diagnostics: Vec<Diagnostic> = Vec::new();
    let mapping = parse_component_mapping(
        &parsed.frontmatter,
        &BTreeSet::new(),
        false,
        path,
        &mut diagnostics,
    );

    if !diagnostics.is_empty() {
        return Err(TemplateError { diagnostics });
    }

    let html = crate::runtime::markdown::markdown_to_html(&parsed.body_markdown);
    let (html, _) = rewrite_mapped_tags(&html, &mapping);
    Ok(html)
}
