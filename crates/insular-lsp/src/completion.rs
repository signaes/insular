//! Completion support for component props and directives.

use std::path::Path;

use insular_core::template::Template;
use lsp_types::{CompletionItem, CompletionItemKind, Position};

/// Provide completion items at the given position.
pub fn provide_completions(source: &str, origin: &Path, position: Position) -> Vec<CompletionItem> {
    let root = super::diagnostics::find_project_root(origin);
    let aliases = super::diagnostics::load_aliases(&root);

    let template = match Template::parse_with_aliases(source, origin, &aliases) {
        Ok(t) => t,
        Err(_) => return Vec::new(),
    };

    let tag = match find_tag_at_position(source, position) {
        Some(t) => t,
        None => return Vec::new(),
    };

    let analyzed = template.analyzed();
    let props: Vec<String> = if let Some(def) = analyzed.imports.values().find(|def| def.tag == tag)
    {
        def.template.props.clone()
    } else {
        analyzed.props.clone()
    };

    props
        .iter()
        .map(|prop| CompletionItem {
            label: prop.clone(),
            kind: Some(CompletionItemKind::PROPERTY),
            detail: Some("component prop".to_string()),
            ..CompletionItem::default()
        })
        .chain(directive_completions())
        .collect()
}

/// Completion items for directive attributes.
fn directive_completions() -> Vec<CompletionItem> {
    let directives = [
        (":if", "Render conditionally"),
        (":else-if", "Continue an :if chain"),
        (":else", "Render when the :if chain did not"),
        (":each", "Repeat for each item"),
        (":html", "Emit raw HTML"),
        (":island", "Hydrate as an island"),
        (":version", "Pin a versioned component"),
        (":bridge", "Fetch via salt bridge"),
        (":bridge-stream", "Subscribe to server-sent events"),
    ];

    directives
        .iter()
        .map(|(name, detail)| CompletionItem {
            label: name.to_string(),
            kind: Some(CompletionItemKind::KEYWORD),
            detail: Some(detail.to_string()),
            ..CompletionItem::default()
        })
        .collect()
}

/// Find the tag name enclosing the cursor position.
fn find_tag_at_position(source: &str, position: Position) -> Option<String> {
    let lines: Vec<&str> = source.lines().collect();
    let line = lines.get(position.line as usize)?;
    let char_count = line.chars().count();
    let idx = (position.character as usize).min(char_count.saturating_sub(1));
    let byte_pos = line.char_indices().nth(idx).map(|(i, _)| i)?;

    let before = &line[..byte_pos];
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
    fn completes_directives_outside_component() {
        let items = provide_completions(
            "<div ></div>",
            Path::new("pages/index.html"),
            Position::new(0, 5),
        );
        assert!(items.iter().any(|i| i.label == ":if"));
    }
}
