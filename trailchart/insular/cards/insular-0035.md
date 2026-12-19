+++
id = "insular-0035"
title = "T24.1 Split view_engine.rs into modules"
state = "done"
owner = "mod-view-engine"
attempts = 1
created = "2026-12-18T18:19:30Z"
+++

Part of insular-0001 / PLAN.md M24 T24.1.

Split crates/insular/src/view_engine.rs (1443 lines) into responsibility modules: view_engine/mod.rs, view_engine/page.rs, view_engine/content.rs, view_engine/assets.rs (adjust to actual seams). Purely structural: preserve exact public API and byte-identical behavior; all tests pass.

Acceptance: each module under 200 lines unless a documented seam justifies it; cargo fmt/clippy/test workspace and scripts/check.sh green.
