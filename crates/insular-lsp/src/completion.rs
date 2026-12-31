//! Completion support for component props and directives.

use std::path::Path;

use lsp_types::{CompletionItem, CompletionItemKind, Position};

/// Provide completion items at the given position.
pub fn provide_completions(source: &str, origin: &Path, position: Position) -> Vec<CompletionItem> {
    let Some(template) = super::diagnostics::parse_document(source, origin) else {
        return Vec::new();
    };

    let tag = match find_tag_at_position(source, position) {
        Some(t) => t,
        None => return Vec::new(),
    };

    let analyzed = template.analyzed();
    let props: Vec<String> = if let Some(def) = analyzed
        .imports
        .values()
        .find(|def| def.tag.eq_ignore_ascii_case(&tag))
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
        let dir = std::env::temp_dir().join(format!("insular-lsp-completion-{n}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn completes_directives_outside_component() {
        let items = provide_completions(
            "<div ></div>",
            Path::new("pages/index.html"),
            Position::new(0, 5),
        );
        assert!(items.iter().any(|i| i.label == ":if"));
    }

    #[test]
    fn completes_page_props_and_directives() {
        let items = provide_completions(
            "<div >{{ user }}</div>",
            Path::new("pages/index.html"),
            Position::new(0, 5),
        );
        let prop = items.iter().find(|item| item.label == "user").unwrap();
        assert_eq!(prop.kind, Some(CompletionItemKind::PROPERTY));
        assert_eq!(prop.detail.as_deref(), Some("component prop"));
        assert!(items.iter().any(|item| item.label == ":if"));
    }

    #[test]
    fn completes_imported_component_props() {
        let dir = temp_dir();
        std::fs::write(dir.join("card.html"), "<div>{{ tone }}</div>").unwrap();
        let origin = dir.join("index.html");
        let source = "<link rel=\"insular-import\" href=\"./card.html\">\n<card ></card>";

        let items = provide_completions(source, &origin, Position::new(1, 6));
        let prop = items.iter().find(|item| item.label == "tone").unwrap();
        assert_eq!(prop.kind, Some(CompletionItemKind::PROPERTY));
        assert_eq!(prop.detail.as_deref(), Some("component prop"));
        assert!(items.iter().any(|item| item.label == ":each"));
    }

    #[test]
    fn completes_imported_component_props_in_markdown() {
        let dir = temp_dir();
        std::fs::create_dir_all(dir.join("components")).unwrap();
        std::fs::create_dir_all(dir.join("content")).unwrap();
        std::fs::write(dir.join("insular.json"), "{}").unwrap();
        std::fs::write(dir.join("components/card.html"), "<div>{{ tone }}</div>").unwrap();
        let origin = dir.join("content/post.md");
        let source = "---\ntitle: Hi\n---\n\n# Hi\n\n<link rel=\"insular-import\" href=\"{{ components('card.html') }}\">\n\n<card ></card>\n";
        let line = source
            .lines()
            .position(|line| line.starts_with("<card"))
            .unwrap() as u32;

        let items = provide_completions(source, &origin, Position::new(line, 6));
        let prop = items.iter().find(|item| item.label == "tone").unwrap();
        assert_eq!(prop.kind, Some(CompletionItemKind::PROPERTY));
        assert!(items.iter().any(|item| item.label == ":each"));
    }

    #[test]
    fn completes_imported_component_props_in_mdx() {
        let dir = temp_dir();
        std::fs::create_dir_all(dir.join("components")).unwrap();
        std::fs::create_dir_all(dir.join("content")).unwrap();
        std::fs::write(dir.join("insular.json"), "{}").unwrap();
        std::fs::write(
            dir.join("components/card.tsx"),
            r#"type Props = { tone: string };
const render = ({ props }: { props: Props }) => <div>{props.tone}</div>;
export const Card = defineComponent({ name: "card", transitions: {}, render });
"#,
        )
        .unwrap();
        let origin = dir.join("content/post.mdx");
        let source = "---\ntitle: Hi\n---\n\nimport Card from \"../components/card.tsx\";\n\n<Card ></Card>\n";
        let line = source
            .lines()
            .position(|line| line.starts_with("<Card"))
            .unwrap() as u32;

        let items = provide_completions(source, &origin, Position::new(line, 6));
        let prop = items.iter().find(|item| item.label == "tone").unwrap();
        assert_eq!(prop.kind, Some(CompletionItemKind::PROPERTY));
    }

    #[test]
    fn returns_empty_for_invalid_template_or_missing_tag() {
        let cases: &[(&str, Position)] = &[
            (r#"<div :if="("></div>"#, Position::new(0, 5)),
            ("<div></div>", Position::new(0, 7)),
            ("<div></div>", Position::new(2, 0)),
        ];

        for (source, position) in cases {
            let items = provide_completions(source, Path::new("pages/index.html"), *position);
            assert!(items.is_empty(), "source {source} at {position:?}");
        }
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
}
