+++
id = "insular-0134"
title = "Analyze markdown content files in insular-lsp (diagnostics, go-to-definition, completion)"
state = "in_progress"
owner = "pi"
claimed_at = "2026-12-26T15:21:25Z"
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
