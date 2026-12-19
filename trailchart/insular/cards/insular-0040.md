+++
id = "insular-0040"
title = "T24.6 Split site/build.rs into modules"
state = "done"
owner = "mod-insular"
attempts = 1
created = "2026-12-18T18:19:30Z"
+++

Part of insular-0001 / PLAN.md M24 T24.6.

Split crates/insular/src/site/build.rs (4612 lines) into modules: build/mod.rs, build/options.rs, build/dynamic.rs, build/sitemap.rs, build/output.rs, build/page.rs (adjust to actual seams). Purely structural: preserve behavior, byte-reproducible output and all tests.

Acceptance: each module under 200 lines unless a documented seam justifies it; site build tests pass; cargo fmt/clippy/test workspace green.
