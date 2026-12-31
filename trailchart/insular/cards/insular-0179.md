+++
id = "insular-0179"
title = "Harden JS bundle scanner and usage-report accounting"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-31T19:34:22Z"
+++

Follow-ups from the GLM review of insular-0177 (non-blocking notes):
- `strip_module_borders` statement scanner (`crates/insular/src/runtime/js_bundle.rs`) does not skip regex literals; a regex containing `;`, `import`/`export` text or braces could desync the scanner and corrupt concatenated salt/motion bundles. Add regex-literal awareness (distinguish regex vs division soundly, reuse a parser/lexer helper if available) with table-driven tests; current outputs must stay byte-identical for existing sources.
- `skip_literal` escape skip advances `index + 2` past a backslash without checking UTF-8 boundaries; make it char-boundary safe and test multibyte content after a backslash.
- `usage-report.mjs` `html-island` profile approximates only the closure of `island.js`; a generated HTML island view importing a module outside that closure (e.g. `drag.js`) would not be counted. Count the actual per-usage closure or make the cap conservative/documented with a check so it cannot undercount silently.
- Update stale size evidence in card insular-0177 Done evidence to mention merged HEAD numbers if appropriate (PLAN §11 row 195 already documents both sets); ensure docs/research numbers stay consistent with measured output.
- Note `islands.rs` now reads handwritten island `.js` via `read_to_string` (UTF-8 diagnostic vs byte copy); confirm/document this contract.

Acceptance: scanner tests cover regex literals and escapes; bundle output unchanged for current salt/motion sources; usage-report accounting accurate; `./scripts/check.sh` green.

## Done evidence

Scanner regex/division awareness + UTF-8-safe escapes/identifiers with table tests; 51 dist inputs old-vs-new strip byte-identical; html-island usage closure tied to generated-view fixture with Rust sync test and unknown-module rejection; UTF-8 island read contract documented and tested for .js/.ts/.tsx; measured html-island 7 modules 26,584/10,519 B, TSX 10 modules 35,619/14,118 B, full 36,890/14,711 B, salt 17,822/9,746 B; full ./scripts/check.sh green (100% lines/functions).
