+++
id = "insular-0042"
title = "Modularize remaining over-200-line files in insular (site + facade)"
state = "done"
owner = "mod-insular"
attempts = 1
created = "2026-12-18T18:19:30Z"
+++

Part of insular-0001 / PLAN.md M24. Split remaining crates/insular source files over 200 lines along real seams: site/salt_assets.rs (~981), site/js_view_codegen.rs (~979), site/test_runner.rs (~970), site/config.rs (~858), site/assets.rs (~654), site/design.rs (~596), site/index.rs (~522), site/pipeline/render.rs (~462), site/markdown.rs (~428), site/css.rs (~428), site/component_assets.rs (~406), site/images.rs (~405), site/components.rs (~339), site/island_assets.rs (~311), codegen.rs (~308), site/props.rs (~236), and any other implementation file still over 200 lines. Purely structural: public API and behavior unchanged; tests move with their code; no coverage loss.

Acceptance: no implementation file over 200 lines unless a written seam justifies it; cargo fmt/clippy/test workspace green.
