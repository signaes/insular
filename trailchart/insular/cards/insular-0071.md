+++
id = "insular-0071"
title = "Move CSS static checks from scripts/check-css.mjs into the Rust CLI"
state = "done"
owner = "port-css-cli"
attempts = 1
created = "2026-12-19T09:39:12Z"
+++

Architectural follow-up raised by the user: scripts/check-css.mjs is a standalone Node script added during CSS work, but CSS validation belongs in the Rust CLI alongside `insular check` and `insular convert colors`, reusing mrk-css color math and the repo's Rust diagnostic/test/coverage infrastructure.

Tasks:
- Port the CSS checks (tokens/raw literals, OKLCH-only colors, contrast in light/dark, reduced-motion, dark token swap, @page/@media print rules, gallery CSS) into a Rust CLI command or `insular check` mode, with text/JSON output and file:line:col diagnostics where applicable.
- Add Rust tests covering accepted/rejected matrices and 100% line/function coverage.
- Wire the Rust command into scripts/check.sh and docs/checks.md, then remove scripts/check-css.mjs.
- Preserve behavior parity with the final JS checker rules (see insular-0063).

## Done evidence

Ported CSS static checks to insular check --css (Rust, text/JSON, file:line:col diagnostics, parity with check-css.mjs); wired scripts/check.sh and docs/checks.md; removed scripts/check-css.mjs; added table-driven unit/integration tests; 100% lines/functions and full ./scripts/check.sh green.
