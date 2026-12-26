+++
id = "insular-0134"
title = "Analyze markdown content files in insular-lsp (diagnostics, go-to-definition, completion)"
state = "done"
owner = "pi"
attempts = 1
created = "2026-12-26T15:21:25Z"
+++

The LSP analyzes only `.html` files: `insular-lsp/src/diagnostics.rs::analyze_document` sends everything else through `Template::parse_with_aliases`, so a `content/**/*.md` page is parsed as raw HTML. Markdown text such as `# Heading` or `**bold**` is treated as template text and component invocations inside raw HTML blocks never resolve; goto-definition and completion use the same HTML-only parse (`goto.rs`, `completion.rs`).

Scope:
- `insular`: expose a public markdown analysis entry, `insular::site::markdown::analyze(source, path, aliases) -> Result<Template, TemplateError>`, that parses frontmatter and the body and runs the same body analysis as the build (`parse_body`), with diagnostics located at markdown lines (run the body through `parse_body` with the markdown path as both origin and display path).
- `insular-lsp`: depend on `insular`; choose the analyzer by file type (`*.md` → markdown analyze, `pages/` or `layouts/` → page, otherwise component). Diagnostics publish its errors; go-to-definition and prop completion use the returned template so component tags and props inside markdown HTML blocks resolve.
- Docs: `crates/insular-cli/docs/lsp.md` feature table and notes cover markdown content files; `crates/insular-lsp/README.md` if it lists scope.
- Tests: `insular` unit tests for `analyze` (clean document, frontmatter error, body error with markdown line); `insular-lsp` tests for markdown diagnostics, goto-definition of an imported component tag and prop completion.

Done when: a clean markdown page yields no diagnostics, a broken one reports the error at its markdown line, goto-definition jumps from a component tag inside a markdown HTML block to the imported component file, completion offers the component props, `./scripts/check.sh` passes at 100% lines/functions, and the docs mention markdown support.

## Done evidence

markdown::analyze public entry; insular-lsp analyzes *.md for diagnostics, goto and completion; docs + tests; commit 8633600

## Done evidence

Commit 8633600: `insular::site::markdown::analyze(source, path, aliases)` parses frontmatter and runs the body through `parse_body`, returning the analyzed `Template` or `TemplateError` diagnostics located at markdown lines. `insular-lsp` depends on `insular` (default features off, `site` on) and `diagnostics::analyze_source` picks the analyzer by file type (`*.md`, `pages/`/`layouts/`, otherwise component); `analyze_document` publishes those diagnostics and the new `parse_document` backs `goto::find_definition` and `completion::provide_completions`, so component tags and props inside markdown HTML blocks resolve. Tests: `analyze_resolves_components_in_a_markdown_document`, `analyze_reports_frontmatter_and_body_errors_at_markdown_lines`; `analyze_document_handles_markdown_content_files`, `finds_definition_for_a_component_tag_in_markdown`, `completes_imported_component_props_in_markdown`. Docs: `lsp.md` feature table, markdown section, VS Code note; insular-cli docs README; insular-lsp README. `./scripts/check.sh` passed in the pre-commit hook (100% lines/functions). Site `site` feature gate documented separately in 3eec0ba.
