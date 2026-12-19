+++
id = "insular-0008"
title = "Move oxc_* pins to workspace dependencies (RUST-07)"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-18T17:00:38Z"
+++

RUST-07: shared dependencies live in [workspace.dependencies].

crates/insular/Cargo.toml pins oxc_allocator, oxc_codegen, oxc_parser, oxc_semantic, oxc_span and oxc_transformer to `=0.96.0` twice: in [dependencies] and again in [build-dependencies].

Move the pins to the workspace table and reference them with `workspace = true` in both sections. Confirm cargo machete, clippy and tests stay clean.
