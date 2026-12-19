+++
id = "insular-0044"
title = "Modularize remaining over-200-line files in insular-macros/email/lsp"
state = "done"
owner = "mod-macros"
attempts = 1
created = "2026-12-18T18:19:30Z"
+++

Part of insular-0001 / PLAN.md M24. Split remaining implementation files over 200 lines in crates/insular-macros (codegen.rs, codegen/util.rs), crates/insular-email, crates/insular-lsp, and crates/insular/build.rs along real seams. PLAN M24 says macro internals only refactored if the split is trivial; document any seam that stays above 200 lines. Purely structural: public API and behavior unchanged; tests move with their code.

Acceptance: no implementation file over 200 lines unless a written seam justifies it; cargo fmt/clippy/test workspace green.
