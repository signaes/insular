+++
id = "insular-0001"
title = "Modularize source files over 200 lines (M24)"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-18T17:00:38Z"
+++

PLAN.md M24; GEN-11 (one file, one idea) and GEN-21 (short functions at one level).

Target is ~100 lines per file, split along real seams, never a file per type. Current largest files:

- crates/insular/src/site/build.rs — 4594 lines
- crates/insular-core/src/template/analyze.rs — 2940
- crates/insular-cli/src/add.rs — 1548
- crates/insular/src/view_engine.rs — 1442
- crates/insular-cli/src/gallery.rs — 1420
- crates/insular-core/src/template/render.rs — 1389
- crates/insular-cli/src/update.rs — 1166
- crates/insular/src/site/salt_assets.rs — 980
- crates/insular/src/site/js_view_codegen.rs — 979
- crates/insular/src/site/config.rs — 857
- crates/insular/src/site/test_runner.rs — 818
- crates/insular-cli/src/main.rs — 709

Acceptance: no implementation file over 200 lines unless a written seam justifies it; rendered output and diagnostics stay byte-identical; scripts/check.sh stays green.

Note (2026-12-19, insular-0069): review finding M4 found production files still
over 200 lines after M24; follow-up cleanup is tracked by insular-0060,
insular-0061, and insular-0062. The gallery styles seam is recorded in PLAN.md
decision 144.
