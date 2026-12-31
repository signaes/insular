//! Go-to-definition for component tags.

use std::path::Path;

use lsp_types::{GotoDefinitionResponse, Position, Url};

/// Find the definition location for the component tag at the given position.
pub fn find_definition(
    source: &str,
    origin: &Path,
    position: Position,
) -> Option<GotoDefinitionResponse> {
    let template = super::diagnostics::parse_document(source, origin)?;
    let tag = find_tag_at_position(source, position)?;

    let analyzed = template.analyzed();
    let import = analyzed
        .imports
        .values()
        .find(|def| def.tag.eq_ignore_ascii_case(&tag))?;
    definition_response(&import.path)
}

fn definition_response(target: &Path) -> Option<GotoDefinitionResponse> {
    let resolved = std::fs::canonicalize(target).unwrap_or_else(|_| target.to_path_buf());
    let url = Url::from_file_path(&resolved).ok()?;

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
    let end = tag_part.find(is_tag_boundary).unwrap_or(tag_part.len());

    let tag = &tag_part[..end];

    if is_opening_tag(tag) {
        Some(tag.to_string())
    } else {
        None
    }
}

fn is_tag_boundary(c: char) -> bool {
    c.is_whitespace() || c == '>' || c == '/'
}

fn is_opening_tag(tag: &str) -> bool {
    !tag.is_empty() && !tag.starts_with('/')
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)] // Tests fail fast by panicking; production paths deny both lints.
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_dir() -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("insular-lsp-goto-{n}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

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

    #[test]
    fn find_tag_at_position_cases() {
        let cases: &[(&str, Position, Option<&str>)] = &[
            ("<div >", Position::new(0, 5), Some("div")),
            ("<div/>", Position::new(0, 2), Some("div")),
            ("</div>", Position::new(0, 3), None),
            ("", Position::new(0, 0), None),
            ("<div>", Position::new(1, 0), None),
            ("plain", Position::new(0, 2), Some("plain")),
        ];

        for (source, position, expected) in cases {
            assert_eq!(
                find_tag_at_position(source, *position),
                expected.map(str::to_string),
                "source {source:?} at {position:?}"
            );
        }
    }

    #[test]
    fn finds_definition_for_imported_tag() {
        let dir = temp_dir();
        let component = dir.join("card.html");
        std::fs::write(&component, "<div>Card</div>").unwrap();
        let origin = dir.join("page.html");
        let source = "<link rel=\"insular-import\" href=\"./card.html\">\n<card></card>";

        let result = find_definition(source, &origin, Position::new(1, 2));
        let expected = definition_response(&component);
        assert_eq!(result, expected);
        assert!(matches!(result, Some(GotoDefinitionResponse::Scalar(_))));
    }

    #[test]
    fn finds_definition_for_a_component_tag_in_markdown() {
        let dir = temp_dir();
        std::fs::create_dir_all(dir.join("components")).unwrap();
        std::fs::create_dir_all(dir.join("content")).unwrap();
        std::fs::write(dir.join("insular.json"), "{}").unwrap();
        let component = dir.join("components/card.html");
        std::fs::write(&component, "<article><slot></slot></article>").unwrap();
        let origin = dir.join("content/post.md");
        let source = "---\ntitle: Hi\n---\n\n# Hi\n\n<link rel=\"insular-import\" href=\"{{ components('card.html') }}\">\n\n<card><p>Child</p></card>\n";
        let line = source
            .lines()
            .position(|line| line.starts_with("<card"))
            .unwrap() as u32;

        let result = find_definition(source, &origin, Position::new(line, 2));
        assert_eq!(result, definition_response(&component));
    }

    #[test]
    fn finds_definition_for_an_mdx_component_tag() {
        let dir = temp_dir();
        std::fs::create_dir_all(dir.join("components")).unwrap();
        std::fs::create_dir_all(dir.join("content")).unwrap();
        std::fs::write(dir.join("insular.json"), "{}").unwrap();
        let component = dir.join("components/card.html");
        std::fs::write(&component, "<article><slot></slot></article>").unwrap();
        let origin = dir.join("content/post.mdx");
        let source = "---\ntitle: Hi\n---\n\nimport Card from \"../components/card.html\";\n\n<Card>Child</Card>\n";
        let line = source
            .lines()
            .position(|line| line.starts_with("<Card"))
            .unwrap() as u32;

        let result = find_definition(source, &origin, Position::new(line, 2));
        assert_eq!(result, definition_response(&component));
    }

    #[test]
    fn returns_none_when_definition_is_unavailable() {
        let dir = temp_dir();
        let origin = dir.join("page.html");

        let parse_error = find_definition(r#"<div :if="("></div>"#, &origin, Position::new(0, 2));
        assert_eq!(parse_error, None);

        let missing_tag = find_definition("<div></div>", &origin, Position::new(0, 7));
        assert_eq!(missing_tag, None);

        let unimported_tag = find_definition("<div></div>", &origin, Position::new(0, 2));
        assert_eq!(unimported_tag, None);
    }

    #[test]
    fn definition_response_rejects_relative_paths() {
        assert_eq!(definition_response(Path::new("relative/card.html")), None);
        assert!(definition_response(Path::new("/tmp/card.html")).is_some());
    }
}
