//! Analyze open documents and publish LSP diagnostics.

use std::path::{Path, PathBuf};

use insular::site::config::ConfigError;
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
///
/// Configuration goes through the validated site config parser: an absent
/// `insular.json` yields empty aliases, while malformed or invalid config
/// returns the parser's typed error naming the offending key.
pub fn load_aliases(root: &Path) -> Result<Aliases, ConfigError> {
    let mut aliases = insular::site::config::load(root)?.aliases;
    let components_root = root.join("components");

    if components_root.is_dir()
        && let Ok(compiled) = insular::site::tsx::compile_components(&components_root)
    {
        for component in compiled {
            aliases = aliases.with_precompiled(component.source, component.template);
        }
        for entry in insular::site::components::discover(&components_root) {
            if let Some(schema) = insular::site::types_sidecar::load_props(&entry.html_path) {
                aliases = aliases.with_prop_schema(entry.html_path, schema);
            }
        }
    }

    let (updated, _) =
        insular::site::mdx::precompile_components(root, aliases, &root.join(".insular"));
    Ok(updated)
}

/// Convert configuration findings into diagnostics on `insular.json`.
fn config_diagnostics(root: &Path, error: &ConfigError) -> Vec<Diagnostic> {
    let path = root.join("insular.json");
    error
        .findings()
        .iter()
        .map(|finding| Diagnostic::new(&path, 1, 1, finding.to_string()))
        .collect()
}

/// Analyze a document and return its diagnostics.
///
/// The file path selects the analyzer: markdown content files, pages and
/// layouts, or components and partials.
pub fn analyze_document(source: &str, origin: &Path) -> Vec<Diagnostic> {
    let root = find_project_root(origin);
    if is_tsx(origin) {
        return insular::site::tsx::typecheck_source(source, origin, Some(&root));
    }
    let aliases = match load_aliases(&root) {
        Ok(aliases) => aliases,
        Err(error) => return config_diagnostics(&root, &error),
    };

    match analyze_source(source, origin, &aliases) {
        Ok(_) => Vec::new(),
        Err(TemplateError { diagnostics }) => diagnostics,
    }
}

/// Analyze a document with the project's aliases, returning the analyzed
/// template or `None` when it has diagnostics.
pub fn parse_document(source: &str, origin: &Path) -> Option<Template> {
    if is_tsx(origin) {
        return None;
    }
    let root = find_project_root(origin);
    let aliases = load_aliases(&root).ok()?;

    analyze_source(source, origin, &aliases).ok()
}

/// Choose the analyzer by file type.
fn analyze_source(
    source: &str,
    origin: &Path,
    aliases: &Aliases,
) -> Result<Template, TemplateError> {
    if is_mdx(origin) {
        insular::site::mdx::analyze(source, origin, aliases)
    } else if is_markdown(origin) {
        insular::site::markdown::analyze(source, origin, aliases)
    } else if is_page_or_layout(origin) {
        Template::parse_page_with_aliases(source, origin, aliases).map(|page| page.template)
    } else {
        Template::parse_with_aliases(source, origin, aliases)
    }
}

/// Determine whether a file is a markdown content document.
fn is_markdown(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("md"))
}

fn is_tsx(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("tsx"))
}

/// Determine whether a file is an MDX content document.
fn is_mdx(path: &Path) -> bool {
    path.extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("mdx"))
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

        let aliases = load_aliases(&dir).unwrap();
        assert_eq!(
            aliases.get("ui-button"),
            Some(&dir.join("components/button"))
        );
        assert_eq!(
            aliases.components_root(),
            Some(dir.join("components").as_path())
        );
        assert_eq!(aliases.content_root(), Some(dir.join("content").as_path()));
    }

    type AliasCase<'a> = (&'a str, Option<&'a str>, &'a [(&'a str, &'a str)]);

    #[test]
    fn load_aliases_accepts_missing_and_valid_configs() {
        let cases: &[AliasCase<'_>] = &[
            ("missing", None, &[]),
            ("no-aliases", Some("{}"), &[]),
            (
                "valid",
                Some(r#"{"aliases":{"ui-button":"components/button"}}"#),
                &[("ui-button", "components/button")],
            ),
            (
                "normalized",
                Some(r#"{"aliases":{"ui-card":"components/../components/card"}}"#),
                &[("ui-card", "components/card")],
            ),
        ];

        for (name, contents, expected) in cases {
            let dir = temp_dir_with(&format!("aliases-{name}"));
            if let Some(contents) = contents {
                std::fs::write(dir.join("insular.json"), contents).unwrap();
            }

            let aliases = load_aliases(&dir).unwrap();
            assert_eq!(aliases.len(), expected.len(), "case {name}");
            assert_eq!(aliases.is_empty(), expected.is_empty(), "case {name}");
            assert_eq!(
                aliases.components_root(),
                Some(dir.join("components").as_path()),
                "case {name}"
            );
            assert_eq!(
                aliases.content_root(),
                Some(dir.join("content").as_path()),
                "case {name}"
            );
            for (key, target) in *expected {
                assert_eq!(aliases.get(key), Some(&dir.join(target)), "case {name}");
            }
        }
    }

    #[test]
    fn load_aliases_rejects_invalid_configs_naming_the_bad_key() {
        let cases: &[(&str, &str, &str)] = &[
            ("invalid-json", "{", "config JSON error"),
            ("non-object", "[]", "config must be a JSON object"),
            (
                "non-string-alias",
                r#"{"aliases":{"bad":1}}"#,
                "alias `bad` must map to a string path",
            ),
            (
                "aliases-not-object",
                r#"{"aliases":[]}"#,
                "invalid value for `aliases`: must be an object",
            ),
            (
                "invalid-key",
                r#"{"aliases":{"button":"components/button"}}"#,
                "invalid alias key `button`",
            ),
            (
                "escaping-path",
                r#"{"aliases":{"escape":"../outside"}}"#,
                "alias `escape` resolves outside the site root",
            ),
            (
                "unknown-key",
                r#"{"mystery":true}"#,
                "unknown config key `mystery`",
            ),
        ];

        for (name, contents, expected) in cases {
            let dir = temp_dir_with(&format!("aliases-error-{name}"));
            std::fs::write(dir.join("insular.json"), contents).unwrap();

            let error = load_aliases(&dir).unwrap_err();
            assert!(error.to_string().contains(expected), "case {name}: {error}");
        }
    }

    #[test]
    fn analyze_document_surfaces_config_errors_as_diagnostics() {
        let cases: &[(&str, &str, &[&str])] = &[
            ("invalid-json", "{", &["config JSON error"]),
            (
                "non-string-alias",
                r#"{"aliases":{"bad":1}}"#,
                &["alias `bad` must map to a string path"],
            ),
            (
                "multiple-findings",
                r#"{"aliases":{"bad":1,"button":"components/button"},"unknown":true}"#,
                &[
                    "alias `bad` must map to a string path",
                    "invalid alias key `button`",
                    "unknown config key `unknown`",
                ],
            ),
        ];

        for (name, contents, expected) in cases {
            let dir = temp_dir_with(&format!("config-diagnostics-{name}"));
            std::fs::write(dir.join("insular.json"), contents).unwrap();
            let page = dir.join("pages/index.html");

            let diagnostics = analyze_document("<div></div>", &page);
            assert_eq!(diagnostics.len(), expected.len(), "case {name}");
            for (diagnostic, message) in diagnostics.iter().zip(*expected) {
                assert_eq!(diagnostic.path, dir.join("insular.json"), "case {name}");
                assert_eq!((diagnostic.line, diagnostic.column), (1, 1), "case {name}");
                assert!(
                    diagnostic.message.contains(message),
                    "case {name}: {diagnostic:?}"
                );
            }
            assert!(
                parse_document("<div></div>", &page).is_none(),
                "case {name}"
            );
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
    fn analyze_document_handles_markdown_content_files() {
        let dir = temp_dir_with("markdown");
        std::fs::create_dir_all(dir.join("components")).unwrap();
        std::fs::create_dir_all(dir.join("content")).unwrap();
        std::fs::write(dir.join("insular.json"), "{}").unwrap();
        std::fs::write(
            dir.join("components/card.html"),
            "<article><h2>{{ title }}</h2><slot></slot></article>",
        )
        .unwrap();
        let path = dir.join("content/post.md");
        let clean = "---\ntitle: Hi\n---\n\n# Hi\n\n\
            <link rel=\"insular-import\" href=\"{{ components('card.html') }}\">\n\n\
            <card title=\"Hi\"><p>Child</p></card>\n";
        assert!(analyze_document(clean, &path).is_empty());

        let diagnostics = analyze_document("# Hi\n\n<div :foo></div>\n", &path);
        assert!(
            diagnostics
                .iter()
                .any(|d| d.message.contains("unknown directive"))
        );
        assert_eq!(diagnostics[0].line, 3);
        assert!(parse_document(clean, &path).is_some());
        assert!(parse_document("# Hi\n\n<div :foo></div>\n", &path).is_none());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn analyze_document_typechecks_tsx_components() {
        let dir = temp_dir_with("tsx");
        std::fs::create_dir_all(dir.join("components")).unwrap();
        std::fs::write(dir.join("insular.json"), "{}").unwrap();
        let path = dir.join("components/card.tsx");
        let clean = r#"import { defineComponent, state } from "@insular/runtime";
type State = { kind: "idle" | "open" };
const spec = state<State>()({ initial: { kind: "idle" }, variants: [{ kind: "idle" }, { kind: "open" }] });
const render = () => <p>ok</p>;
export const Card = defineComponent({ name: "card", state: spec, transitions: {}, render });
"#;
        assert!(analyze_document(clean, &path).is_empty());
        assert!(parse_document(clean, &path).is_none());

        let bad = r#"import { defineComponent } from "@insular/runtime";
import pkg from "lodash";
const render = () => <p>bad</p>;
export const Card = defineComponent({ name: "card", transitions: {}, render });
"#;
        let diagnostics = analyze_document(bad, &path);
        assert!(
            diagnostics
                .iter()
                .any(|item| item.message.contains("must be a relative path")),
            "{diagnostics:?}"
        );
        assert_eq!(diagnostics[0].path, path);
        assert_eq!(diagnostics[0].line, 2);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn analyze_document_typechecks_tsx_pages_and_layouts() {
        let dir = temp_dir_with("tsx-pages");
        std::fs::create_dir_all(dir.join("pages")).unwrap();
        std::fs::create_dir_all(dir.join("layouts")).unwrap();
        std::fs::write(dir.join("insular.json"), "{}").unwrap();

        let page = dir.join("pages/about.tsx");
        let clean = r#"import { definePage } from "@insular/runtime";
export type Props = { title: string };
const render = ({ props }: { props: Props }) => <h1>{props.title}</h1>;
export const Page = definePage<Props>({ defaults: { title: "Hi" }, render });
"#;
        let clean_diagnostics = analyze_document(clean, &page);
        assert!(clean_diagnostics.is_empty(), "{clean_diagnostics:?}");

        let bad = r#"import { definePage } from "@insular/runtime";
const render = () => <p>Bad</p>;
export const Page = definePage({ transitions: {}, render });
"#;
        let diagnostics = analyze_document(bad, &page);
        let located = diagnostics
            .iter()
            .find(|item| {
                item.message
                    .contains("does not support option `transitions`")
            })
            .expect("page option diagnostic");
        assert_eq!(located.path, page);
        assert_eq!(located.line, 3);
        assert!(located.column > 1);

        let layout = dir.join("layouts/base.tsx");
        let clean_layout = r#"import { defineLayout } from "@insular/runtime";
const render = () => <main><slot></slot></main>;
export const Base = defineLayout({ render });
"#;
        let layout_diagnostics = analyze_document(clean_layout, &layout);
        assert!(layout_diagnostics.is_empty(), "{layout_diagnostics:?}");

        let bad_layout = r#"import { defineLayout } from "@insular/runtime";
const render = () => <main><slot></slot></main>;
export const Base = defineLayout({ defaults: {}, render });
"#;
        let diagnostics = analyze_document(bad_layout, &layout);
        assert!(
            diagnostics.iter().any(|item| item.path == layout
                && item.line == 3
                && item.message.contains("does not support option `defaults`")),
            "{diagnostics:?}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn analyze_document_ignores_broken_tsx_components_while_loading_aliases() {
        let dir = temp_dir_with("mdx-broken-tsx");
        std::fs::create_dir_all(dir.join("components")).unwrap();
        std::fs::create_dir_all(dir.join("content")).unwrap();
        std::fs::write(dir.join("insular.json"), "{}").unwrap();
        std::fs::write(
            dir.join("components/broken.tsx"),
            "export const Broken = defineComponent({ transitions: {} });",
        )
        .unwrap();
        let path = dir.join("content/post.mdx");
        assert!(analyze_document("# Hi\n", &path).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn analyze_document_handles_mdx_content_files() {
        let dir = temp_dir_with("mdx");
        std::fs::create_dir_all(dir.join("components")).unwrap();
        std::fs::create_dir_all(dir.join("content")).unwrap();
        std::fs::write(dir.join("insular.json"), "{}").unwrap();
        std::fs::write(
            dir.join("components/card.html"),
            "<article><h2>{{ title }}</h2><slot></slot></article>",
        )
        .unwrap();
        let path = dir.join("content/post.mdx");
        let clean = "---\ntitle: Hi\n---\n\nimport Card from \"../components/card.html\";\n\n# {title}\n\n<Card title=\"Hi\"></Card>\n";
        assert!(analyze_document(clean, &path).is_empty());
        assert!(parse_document(clean, &path).is_some());

        let scoped = "---\ntitle: Hi\n---\n\nimport Card from \"@insular/components/card.html\";\n\n# {title}\n\n<Card title=\"Hi\"></Card>\n";
        assert!(analyze_document(scoped, &path).is_empty());
        assert!(parse_document(scoped, &path).is_some());

        let invalid = "---\ntitle: Hi\n---\n\n{count % 2}\n";
        let diagnostics = analyze_document(invalid, &path);
        assert!(
            diagnostics
                .iter()
                .any(|d| d.message.contains("unsupported binary operator")),
            "{diagnostics:?}"
        );
        assert_eq!(diagnostics[0].line, 5);
        assert!(parse_document(invalid, &path).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn analyze_document_resolves_content_imports_and_helper() {
        let dir = temp_dir_with("content");
        std::fs::create_dir_all(dir.join("content/blog")).unwrap();
        std::fs::write(dir.join("insular.json"), "{}").unwrap();
        std::fs::write(dir.join("content/note.md"), "# Note\n").unwrap();
        std::fs::write(dir.join("content/blog/post.mdx"), "# Post\n").unwrap();

        let mdx_path = dir.join("content/nested/page.mdx");
        let scoped = "---\ntitle: Hi\n---\n\nimport Note from \"@insular/content/note.md\";\nimport Post from \"@insular/content/blog/post.mdx\";\n\n<Note />\n\n<Post />\n";
        assert!(analyze_document(scoped, &mdx_path).is_empty());
        assert!(parse_document(scoped, &mdx_path).is_some());

        let missing = "import Note from \"@insular/content/missing.md\";\n\n<Note />\n";
        let diagnostics = analyze_document(missing, &mdx_path);
        assert!(
            diagnostics.iter().any(|d| d
                .message
                .contains("unknown content import `@insular/content/missing.md`")
                && d.line == 1),
            "{diagnostics:?}"
        );

        let page_path = dir.join("pages/index.html");
        let helper = "<link rel=\"insular-import\" href=\"{{ content('note.md') }}\" as=\"note\">\n<note></note>";
        assert!(analyze_document(helper, &page_path).is_empty());
        assert!(parse_document(helper, &page_path).is_some());

        let supported =
            "<link rel=\"insular-import\" href=\"{{ content('blog/post.mdx') }}\">\n<post></post>";
        assert!(analyze_document(supported, &page_path).is_empty());

        let _ = std::fs::remove_dir_all(&dir);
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

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod sidecar_tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn analyze_document_uses_component_sidecar_metadata() {
        let dir = std::env::temp_dir().join(format!("insular-lsp-sidecar-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("components")).unwrap();
        std::fs::create_dir_all(dir.join("pages")).unwrap();
        std::fs::write(dir.join("insular.json"), "{}").unwrap();
        std::fs::write(dir.join("components/card.html"), "<div>{{ label }}</div>").unwrap();
        std::fs::write(
            dir.join("components/card.types.ts"),
            "export type Props = { label: string };\n",
        )
        .unwrap();
        let page = dir.join("pages/index.html");
        let source = "<link rel=\"insular-import\" href=\"../components/card.html\">\n<card extra=\"x\"></card>";
        std::fs::write(&page, source).unwrap();
        let diagnostics = analyze_document(source, &page);
        assert!(
            diagnostics
                .iter()
                .any(|diagnostic| diagnostic.message.contains("unknown prop `extra`")),
            "{diagnostics:?}"
        );
        assert!(
            diagnostics
                .iter()
                .any(|diagnostic| diagnostic.message.contains("missing required prop `label`")),
            "{diagnostics:?}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn sidecar_lookup_handles_absent_components() {
        let dir: PathBuf =
            std::env::temp_dir().join(format!("insular-lsp-sidecar-empty-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("components")).unwrap();
        std::fs::write(dir.join("components/card.html"), "<div>{{ label }}</div>").unwrap();
        let aliases = load_aliases(&dir).unwrap();
        assert!(
            aliases
                .prop_schema(&dir.join("components/card.html"))
                .is_none()
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
