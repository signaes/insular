+++
id = "insular-0171"
title = "Salt runtime must ignore compact TSX island salt bindings"
state = "done"
owner = "hermes"
attempts = 1
created = "2026-12-30T16:23:10Z"
+++

Problem: TSX island components emit compact salt attributes shaped as {"a":["action"]} (for example data-insular-salt-click), while the Salt runtime parser expects full bindings with m and f arrays. When a page contains TSX islands and also ships the Salt bundle, Salt scans every data-insular-salt-* attribute, logs 'insular: salt binding ... invalid m; invalid f' for every island binding, and can produce hundreds of console errors on a single page.

Scope: make the Salt runtime skip compact TSX island bindings (or parse them without errors), or make the TSX island codegen emit canonical salt binding data without changing island runtime behavior. Prefer identifying binding ownership so the Salt bundle and island runtime do not fight over the same attribute; ensure a TSX island on a page with Salt usage produces no false error logs while both runtimes still handle their own events. Add regression tests covering a TSX island with salt click/submit/keydown bindings on a page that includes the Salt bundle, update salt docs/analyzer if needed, and keep bundle size budgets/tree-shaking intact.

## Done evidence

Salt usage collection now ignores compact TSX island bindings inside island roots while still collecting canonical m/f bindings for HTML-component islands and bridge attributes; Salt runtime silently skips compact island bindings on mount. Implemented with mrk_parse_html document parsing, updated salt docs/changelog, added JS and Rust regression tests, and released 0.6.0-alpha.11 (tag pushed, six crates published).
