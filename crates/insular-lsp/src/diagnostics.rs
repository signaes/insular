//! Analyze open documents and publish LSP diagnostics.

use std::path::{Path, PathBuf};

use insular_core::error::{Diagnostic, TemplateError};
use insular_core::template::{Aliases, Template};
use lsp_types::{Diagnostic as LspDiagnostic, DiagnosticSeverity, Position, Range};

/// Find the project root by walking up from `start` looking for `insular.json`.
///
/// If no config file is found, `start` is returned.
pub fn find_project_root(start: &Path) -> PathBuf {
    let mut current = if start.is_file() {
        start.parent().unwrap_or(start)
    } else {
        start
    };

    loop {
        if current.join("insular.json").is_file() {
            return current.to_path_buf();
        }

        match current.parent() {
            Some(parent) => current = parent,
            None => return start.to_path_buf(),
        }
    }
}

/// Load global aliases from `insular.json` in the project root, together with
/// the site's components root for `{{ components('...') }}` imports.
pub fn load_aliases(root: &Path) -> Aliases {
    let aliases = Aliases::new().with_components_root(root.join("components"));
    let path = root.join("insular.json");
    let Ok(contents) = std::fs::read_to_string(&path) else {
        return aliases;
    };

    let Ok(value) = serde_json::from_str::<serde_json::Value>(&contents) else {
        return aliases;
    };

    let Some(obj) = value.as_object() else {
        return aliases;
    };

    let Some(aliases_value) = obj.get("aliases") else {
        return aliases;
    };

    let Some(map) = aliases_value.as_object() else {
        return aliases;
    };

    let mut aliases = aliases;
    for (key, value) in map {
        let Some(target) = value.as_str() else {
            continue;
        };
        aliases.insert(key.clone(), root.join(target));
    }

    aliases
}

/// Analyze a document and return its diagnostics.
///
/// The file path determines whether page analysis or component analysis is used.
pub fn analyze_document(source: &str, origin: &Path) -> Vec<Diagnostic> {
    let root = find_project_root(origin);
    let aliases = load_aliases(&root);

    let result = if is_page_or_layout(origin) {
        Template::parse_page_with_aliases(source, origin, &aliases).map(|_| ())
    } else {
        Template::parse_with_aliases(source, origin, &aliases).map(|_| ())
    };

    match result {
        Ok(_) => Vec::new(),
        Err(TemplateError { diagnostics }) => diagnostics,
    }
}

/// Determine whether a file should be analyzed as a page/layout.
fn is_page_or_layout(path: &Path) -> bool {
    path.components().any(|c| {
        let name = c.as_os_str().to_string_lossy();
        is_page_or_layout_name(&name)
    })
}

fn is_page_or_layout_name(name: &str) -> bool {
    name == "pages" || name == "layouts"
}

/// Convert an insular diagnostic to an LSP diagnostic.
pub fn to_lsp_diagnostic(diagnostic: &Diagnostic) -> LspDiagnostic {
    let line = diagnostic.line.saturating_sub(1) as u32;
    let column = diagnostic.column.saturating_sub(1) as u32;

    LspDiagnostic {
        range: Range {
            start: Position {
                line,
                character: column,
            },
            end: Position {
                line,
                character: column + 1,
            },
        },
        severity: Some(DiagnosticSeverity::ERROR),
        code: None,
        code_description: None,
        source: Some("insular".to_string()),
        message: diagnostic.message.clone(),
        related_information: None,
        tags: None,
        data: None,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)] // Tests fail fast by panicking; production paths deny both lints.
mod tests {
    use super::*;
    use std::io::Write;

    fn temp_dir_with(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("insular-lsp-tests-{name}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn find_project_root_finds_insular_json() {
        let dir = temp_dir_with("root");
        std::fs::File::create(dir.join("insular.json")).unwrap();
        let nested = dir.join("pages");
        std::fs::create_dir(&nested).unwrap();
        assert_eq!(find_project_root(&nested), dir);
    }

    #[test]
    fn find_project_root_from_file_and_without_config() {
        let dir = temp_dir_with("root-file");
        std::fs::File::create(dir.join("insular.json")).unwrap();
        let page = dir.join("page.html");
        std::fs::write(&page, "<div></div>").unwrap();
        assert_eq!(find_project_root(&page), dir);

        let bare = temp_dir_with("no-config");
        assert_eq!(find_project_root(&bare), bare);
        let file = bare.join("page.html");
        std::fs::write(&file, "<div></div>").unwrap();
        assert_eq!(find_project_root(&file), file);
    }

    #[test]
    fn load_aliases_parses_config() {
        let dir = temp_dir_with("aliases");
        let mut file = std::fs::File::create(dir.join("insular.json")).unwrap();
        file.write_all(br#"{"aliases": {"ui-button": "components/button"}}"#)
            .unwrap();

        let aliases = load_aliases(&dir);
        assert_eq!(
            aliases.get("ui-button"),
            Some(&dir.join("components/button"))
        );
    }

    type AliasCase<'a> = (&'a str, Option<&'a str>, &'a [(&'a str, &'a str)]);

    #[test]
    fn load_aliases_handles_missing_and_invalid_configs() {
        let cases: &[AliasCase<'_>] = &[
            ("missing", None, &[]),
            ("invalid-json", Some("{"), &[]),
            ("non-object", Some("[]"), &[]),
            ("no-aliases", Some("{}"), &[]),
            ("aliases-not-object", Some(r#"{"aliases":[]}"#), &[]),
            (
                "mixed-values",
                Some(r#"{"aliases":{"bad":1,"good":"components/card"}}"#),
                &[("good", "components/card")],
            ),
        ];

        for (name, contents, expected) in cases {
            let dir = temp_dir_with(&format!("aliases-{name}"));
            if let Some(contents) = contents {
                std::fs::write(dir.join("insular.json"), contents).unwrap();
            }

            let aliases = load_aliases(&dir);
            assert_eq!(aliases.len(), expected.len(), "case {name}");
            assert_eq!(aliases.is_empty(), expected.is_empty(), "case {name}");
            for (key, target) in *expected {
                assert_eq!(aliases.get(key), Some(&dir.join(target)), "case {name}");
            }
        }
    }

    #[test]
    fn analyze_document_reports_unknown_directive() {
        let source = r#"<div :foo></div>"#;
        let path = Path::new("pages/index.html");
        let diagnostics = analyze_document(source, path);
        assert!(
            diagnostics
                .iter()
                .any(|d| d.message.contains("unknown directive"))
        );
    }

    #[test]
    fn analyze_document_selects_page_layout_or_component_parser() {
        let cases: &[(&str, &str, bool)] = &[
            ("pages/index.html", "<div :foo></div>", true),
            ("layouts/base.html", "<div :foo></div>", true),
            ("components/card.html", "<div :foo></div>", true),
            ("pages/index.html", "<div></div>", false),
            ("components/card.html", "<div></div>", false),
        ];

        for (path, source, has_diagnostics) in cases {
            let diagnostics = analyze_document(source, Path::new(path));
            assert_eq!(!diagnostics.is_empty(), *has_diagnostics, "path {path}");
        }
    }

    #[test]
    fn to_lsp_diagnostic_maps_location() {
        let cases: &[(usize, usize, u32, u32)] = &[(3, 5, 2, 4), (0, 0, 0, 0)];
        for (line, column, expected_line, expected_character) in cases {
            let diagnostic = Diagnostic::new("x.html", *line, *column, "boom");
            let lsp = to_lsp_diagnostic(&diagnostic);
            assert_eq!(lsp.range.start.line, *expected_line);
            assert_eq!(lsp.range.start.character, *expected_character);
            assert_eq!(lsp.range.end.line, *expected_line);
            assert_eq!(lsp.range.end.character, *expected_character + 1);
        }
    }
}
