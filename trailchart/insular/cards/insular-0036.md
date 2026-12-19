+++
id = "insular-0036"
title = "T24.2 Split template/render.rs into modules"
state = "done"
owner = "mod-core"
attempts = 1
created = "2026-12-18T18:19:30Z"
+++

Part of insular-0001 / PLAN.md M24 T24.2.

Split crates/insular-core/src/template/render.rs (1390 lines) into modules: render/mod.rs, render/element.rs, render/component.rs, render/salt.rs, render/slot.rs (adjust to actual seams). Purely structural: preserve public API and byte-identical output; parity tests pass.

Acceptance: each module under 200 lines unless a documented seam justifies it; cargo fmt/clippy/test workspace green.
