+++
id = "insular-0060"
title = "M4 Trim/split remaining over-200-line insular-cli files"
state = "done"
owner = "fix-cli"
attempts = 1
created = "2026-12-19T09:32:29Z"
+++

Review finding M4 (CLI part). M24 acceptance says implementation modules under 200 lines unless documented seam; these production files still exceed 200:
- crates/insular-cli/src/gallery/mod.rs (232)
- crates/insular-cli/src/add/install.rs (204)
- crates/insular-cli/src/add/mod.rs (204)

Split/trim along real seams (or add a documented §11 seam exception only if justified). Preserve public API/behavior and tests. Verify cargo fmt/clippy/test workspace green.
