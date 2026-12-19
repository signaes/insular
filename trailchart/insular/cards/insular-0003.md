+++
id = "insular-0003"
title = "Deny clippy::unwrap_used and remove unwrap/expect from non-test paths (RUST-10 / GEN-02)"
state = "done"
owner = "rust-quality"
attempts = 1
created = "2026-12-18T17:00:38Z"
+++

Non-test code still has roughly 111 `.unwrap()` / `.expect(` calls. Largest offenders: crates/insular/src/site/js_view_codegen.rs (52), crates/insular-core/src/template/salt/parser.rs (12), crates/insular-cli/src/gallery.rs (10), crates/insular-core/src/json.rs (7), crates/insular-core/src/expr/parser.rs (5), crates/insular/build.rs (4), crates/insular-core/src/expr/lexer.rs (4).

Add `#![deny(clippy::unwrap_used)]` to every crate, route fallible input through typed errors with context, and keep only invariant panics with a comment plus a documented override.

Acceptance: the lint is denied workspace-wide and clippy passes without blanket allows.
