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

/// Load global aliases from `insular.json` in the project root.
pub fn load_aliases(root: &Path) -> Aliases {
    let path = root.join("insular.json");
    let Ok(contents) = std::fs::read_to_string(&path) else {
        return Aliases::new();
    };

    let Ok(value) = serde_json::from_str::<serde_json::Value>(&contents) else {
        return Aliases::new();
    };

    let mut aliases = Aliases::new();
    let Some(obj) = value.as_object() else {
        return aliases;
    };

    let Some(aliases_value) = obj.get("aliases") else {
        return aliases;
    };

    let Some(map) = aliases_value.as_object() else {
        return aliases;
    };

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
        name == "pages" || name == "layouts"
    })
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
    fn to_lsp_diagnostic_maps_location() {
        let diagnostic = Diagnostic::new("x.html", 3, 5, "boom");
        let lsp = to_lsp_diagnostic(&diagnostic);
        assert_eq!(lsp.range.start.line, 2);
        assert_eq!(lsp.range.start.character, 4);
    }
}
