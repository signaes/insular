+++
id = "insular-0132"
title = "Clear the three insular-0131 review nits (LSP shadow, diagnostic spans, Aliases index panic)"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-25T22:56:58Z"
+++

Three non-blocking nits from the GLM-5.3-Flash review of insular-0131 (commit `28e698a`), to clear before the adabwahisab card uses the helper:

1. **Reads oddly:** `crates/insular-lsp/src/diagnostics.rs:(load_aliases)` does `let mut aliases = aliases;` after early returns. Build one `mut aliases` from the start (`Aliases::new().with_components_root(root.join("components"))`), return it on any early exit, and fill it without shadowing.
2. **Span inconsistency:** expression errors (`parse_import_href` / unsafe path) point at `href_attr.name_span`, while unknown-component points at `el.span` (`crates/insular-core/src/template/analyze/import.rs`). Use one span for every import diagnostic — `el.span` (the import line, column 1) — so `insular check` reports each import problem at the same place in markdown and HTML.
3. **Panicking index:** `impl Index<&str> for Aliases` (`crates/insular-core/src/template/analyze/mod.rs`) panics on a missing key; callers guard with `contains_key` today but it is a latent trap. Remove the impl and have the config tests use `get(...)`.

Done when: the three changes are in; `./scripts/check.sh` passes (100% lines/functions coverage); tests that used `aliases["…"]` use `get(...)`.

## Done evidence

Commit ac7e4ce: load_aliases in insular-lsp now builds one mut Aliases (with components root) from the start and returns it on early exits (no let mut aliases = aliases shadow); import.rs reports expression errors and unsafe component paths at el.span like unknown-component; Index<&str> for Aliases removed and the two config tests use get(...). cargo test + clippy + ./scripts/check.sh (pre-commit hook) passed incl. 100% lines/functions coverage.
