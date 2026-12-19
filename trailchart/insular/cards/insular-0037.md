+++
id = "insular-0037"
title = "T24.3 Split cli/gallery.rs into modules"
state = "done"
owner = "mod-cli"
attempts = 1
created = "2026-12-18T18:19:30Z"
+++

Part of insular-0001 / PLAN.md M24 T24.3.

Split crates/insular-cli/src/gallery.rs (1730 lines) into modules: gallery/mod.rs, gallery/handlers.rs, gallery/preview.rs, gallery/assets.rs (adjust to actual seams). Purely structural: preserve behavior and tests; gallery builds and tests pass.

Acceptance: each module under 200 lines unless a documented seam justifies it; cargo fmt/clippy/test workspace green.
