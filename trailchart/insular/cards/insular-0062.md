+++
id = "insular-0062"
title = "M4 Trim/split remaining over-200-line macros/lsp files"
state = "done"
owner = "fix-macros"
attempts = 1
created = "2026-12-19T09:32:29Z"
+++

Review finding M4 (macros/lsp part). M24 acceptance says implementation modules under 200 lines unless documented seam; remaining over-200 production file:
- crates/insular-macros/src/codegen/runtime.rs (209)
Also review inline-test-heavy files such as crates/insular-lsp/src/lib.rs (review says 482 total) and split tests into modules if the rule applies to whole files.

Split/trim along real seams (or add a documented §11 seam exception only if justified). Preserve public API/behavior and tests. Verify cargo fmt/clippy/test workspace green.
