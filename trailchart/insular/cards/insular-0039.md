+++
id = "insular-0039"
title = "T24.5 Split template/analyze.rs into modules"
state = "done"
owner = "mod-core"
attempts = 1
created = "2026-12-18T18:19:30Z"
+++

Part of insular-0001 / PLAN.md M24 T24.5.

Split crates/insular-core/src/template/analyze.rs (3047 lines) into modules: analyze/mod.rs, analyze/import.rs, analyze/salt.rs, analyze/bridge.rs, analyze/element.rs, analyze/component.rs (adjust to actual seams). Purely structural: preserve public API, diagnostics and byte-identical behavior; analyzer tests pass.

Acceptance: each module under 200 lines unless a documented seam justifies it; cargo fmt/clippy/test workspace green.
