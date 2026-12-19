+++
id = "insular-0061"
title = "M4 Trim/split remaining over-200-line insular files"
state = "done"
owner = "fix-insular"
attempts = 1
created = "2026-12-19T09:32:29Z"
+++

Review finding M4 (insular part). M24 acceptance says implementation modules under 200 lines unless documented seam; these production files still exceed 200:
- crates/insular/src/site/css/rewrite.rs (224)
- crates/insular/src/site/salt_assets/usage.rs (219)
- crates/insular/src/site/markdown/to_markdown.rs (212)
- crates/insular/src/site/build/sitemap.rs (203)

Split/trim along real seams (or add a documented §11 seam exception only if justified). Preserve public API/byte-identical output and tests. Verify cargo fmt/clippy/test workspace green.
