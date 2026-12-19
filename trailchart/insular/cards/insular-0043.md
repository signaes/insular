+++
id = "insular-0043"
title = "Modularize remaining over-200-line files in insular-cli"
state = "done"
owner = "mod-cli"
attempts = 1
created = "2026-12-18T18:19:30Z"
+++

Part of insular-0001 / PLAN.md M24. Split remaining crates/insular-cli source files over 200 lines along real seams: update.rs (~1148), package.rs (~491), dev.rs (~466), health.rs (~436), generate.rs (~429), git.rs (~393), status.rs (~391), lock.rs (~357), clone.rs (~342), cli/dispatch.rs (~312), convert_cmd.rs (~240), docs_cmd.rs (~235), check.rs (~223), cli/args/component.rs (~205), and any other implementation file still over 200 lines. Purely structural: public API and behavior unchanged; tests move with their code; no coverage loss.

Acceptance: no implementation file over 200 lines unless a written seam justifies it; cargo fmt/clippy/test workspace green.
