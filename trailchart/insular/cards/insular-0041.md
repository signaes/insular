+++
id = "insular-0041"
title = "Modularize remaining over-200-line files in insular-core"
state = "done"
owner = "mod-core"
attempts = 1
created = "2026-12-18T18:19:30Z"
+++

Part of insular-0001 / PLAN.md M24. Split remaining crates/insular-core source files over 200 lines along real seams: json.rs (~550), template/salt/parser.rs (~391), expr/lexer.rs (~360), expr/parser.rs (~347), value.rs (~346), expr/eval.rs (~254), template/ast.rs (~244), template/salt/lexer.rs (~205), and any other implementation file still over 200 lines. Purely structural: public API and behavior unchanged; tests move with their code; no coverage loss.

Acceptance: no implementation file over 200 lines unless a written seam justifies it; cargo fmt/clippy/test workspace green.
