//! Go-to-definition for component tags.

use std::path::Path;

use insular_core::template::Template;
use lsp_types::{GotoDefinitionResponse, Position, Url};

/// Find the definition location for the component tag at the given position.
pub fn find_definition(
    source: &str,
    origin: &Path,
    position: Position,
) -> Option<GotoDefinitionResponse> {
    let root = super::diagnostics::find_project_root(origin);
    let aliases = super::diagnostics::load_aliases(&root);

    let template = Template::parse_with_aliases(source, origin, &aliases).ok()?;
    let tag = find_tag_at_position(source, position)?;

    let analyzed = template.analyzed();
    let import = analyzed.imports.values().find(|def| def.tag == tag)?;
    let target = &import.path;
    let url = Url::from_file_path(target).ok()?;

    Some(GotoDefinitionResponse::Scalar(lsp_types::Location {
        uri: url,
        range: lsp_types::Range {
            start: lsp_types::Position::new(0, 0),
            end: lsp_types::Position::new(0, 0),
        },
    }))
}

/// Find the tag name at the given cursor position.
fn find_tag_at_position(source: &str, position: Position) -> Option<String> {
    let lines: Vec<&str> = source.lines().collect();
    let line = lines.get(position.line as usize)?;
    let char_count = line.chars().count();
    let idx = (position.character as usize).min(char_count.saturating_sub(1));
    let byte_pos = line.char_indices().nth(idx).map(|(i, _)| i)?;

    let before = &line[..byte_pos];

    // Look backwards for `<` or `</` and forwards for the tag boundary.
    let start = before.rfind('<').map(|i| i + 1).unwrap_or(0);
    let tag_part = &line[start..];
    let end = tag_part
        .find(|c: char| c.is_whitespace() || c == '>' || c == '/')
        .unwrap_or(tag_part.len());

    let tag = &tag_part[..end];
    if tag.is_empty() || tag.starts_with('/') {
        None
    } else {
        Some(tag.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_tag_at_position() {
        let source = "<my-component></my-component>";
        let pos = Position::new(0, 3);
        assert_eq!(
            find_tag_at_position(source, pos),
            Some("my-component".to_string())
        );
    }

    #[test]
    fn ignores_closing_tag() {
        let source = "</my-component>";
        let pos = Position::new(0, 4);
        assert_eq!(find_tag_at_position(source, pos), None);
    }
}
