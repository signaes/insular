//! Hover information for directives and props.

use lsp_types::{Hover, HoverContents, MarkupContent, MarkupKind, Position};

/// Return hover information at the given position.
pub fn hover_at(source: &str, position: Position) -> Option<Hover> {
    let token = token_at_position(source, position)?;

    let docs = directive_docs(&token).or_else(|| prop_docs(&token));
    docs.map(|value| Hover {
        contents: HoverContents::Markup(MarkupContent {
            kind: MarkupKind::Markdown,
            value,
        }),
        range: None,
    })
}

fn directive_docs(token: &str) -> Option<String> {
    match token {
        ":if" => Some("Render the element only when the expression is truthy.".to_string()),
        ":else-if" => Some("Continue an `:if` chain with another condition.".to_string()),
        ":else" => Some("Render when the `:if` chain did not match.".to_string()),
        ":each" => Some("Repeat the element for each item in a list.".to_string()),
        ":html" => Some("Replace children with raw HTML. Use with care.".to_string()),
        ":island" => Some("Hydrate the component in the browser.".to_string()),
        ":version" => Some("Pin a versioned component to a specific release.".to_string()),
        ":bridge" => Some("Turn an anchor or form into a salt bridge request.".to_string()),
        ":bridge-stream" => Some("Subscribe to server-sent events on this element.".to_string()),
        _ => None,
    }
}

fn prop_docs(_token: &str) -> Option<String> {
    // v1 does not introspect individual prop documentation.
    None
}

/// Extract the token at the cursor position.
fn token_at_position(source: &str, position: Position) -> Option<String> {
    let lines: Vec<&str> = source.lines().collect();
    let line = lines.get(position.line as usize)?;
    let chars: Vec<char> = line.chars().collect();
    let idx = position.character as usize;

    if idx >= chars.len() {
        return None;
    }

    let start = (0..idx)
        .rev()
        .find(|&i| is_token_boundary(chars[i]))
        .map(|i| i + 1)
        .unwrap_or(0);
    let end = (idx..chars.len())
        .find(|&i| is_token_boundary(chars[i]))
        .unwrap_or(chars.len());

    let token: String = chars[start..end].iter().collect();

    if token.is_empty() { None } else { Some(token) }
}

fn is_token_boundary(c: char) -> bool {
    c.is_whitespace() || c == '<' || c == '>' || c == '=' || c == '"' || c == '\'' || c == '/'
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)] // Tests fail fast by panicking; production paths deny both lints.
mod tests {
    use super::*;

    #[test]
    fn hovers_directive() {
        let source = r#"<div :if="show">"#;
        let pos = Position::new(0, 6);
        let hover = hover_at(source, pos).unwrap();
        assert!(matches!(
            hover.contents,
            HoverContents::Markup(MarkupContent { value, .. }) if value.contains("truthy")
        ));
    }

    #[test]
    fn hovers_every_directive() {
        let cases: &[(&str, &str)] = &[
            (":if", "truthy"),
            (":else-if", "Continue an `:if` chain"),
            (":else", "did not match"),
            (":each", "each item"),
            (":html", "raw HTML"),
            (":island", "Hydrate"),
            (":version", "versioned component"),
            (":bridge", "salt bridge"),
            (":bridge-stream", "server-sent events"),
        ];

        for (directive, expected) in cases {
            let source = format!("<div {directive}=\"show\">");
            let hover = hover_at(&source, Position::new(0, 6)).unwrap();
            assert!(
                matches!(
                    hover.contents,
                    HoverContents::Markup(MarkupContent { ref value, .. }) if value.contains(expected)
                ),
                "directive {directive}"
            );
        }
    }

    #[test]
    fn no_hover_for_unknown_token() {
        let source = r#"<div>"#;
        let pos = Position::new(0, 2);
        assert!(hover_at(source, pos).is_none());
    }

    #[test]
    fn no_hover_at_line_or_character_edges() {
        let cases: &[(&str, Position)] = &[
            ("<div>", Position::new(0, 5)),
            ("<div>", Position::new(0, 0)),
            ("", Position::new(0, 0)),
            ("<div>", Position::new(1, 0)),
        ];

        for (source, position) in cases {
            assert!(
                hover_at(source, *position).is_none(),
                "source {source:?} at {position:?}"
            );
        }
    }
}
