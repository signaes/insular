+++
id = "insular-0006"
title = "Remove #[allow] attributes and fix the shape (RUST-01 / RUST-02)"
state = "done"
owner = "rust-cli-cleanup"
attempts = 2
created = "2026-12-18T17:00:38Z"
+++

RUST-01 says a warning is work, not noise, and forbids `#[allow]` to silence it.

Current allows:
- clippy::too_many_arguments: crates/insular-cli/src/update.rs:72,117,147,376; crates/insular-cli/src/lock.rs:92; crates/insular-core/src/template/render.rs:414; crates/insular/src/site/images.rs:135
- dead_code: crates/insular-cli/src/lock.rs:121,154; crates/insular-email/src/template.rs:79; crates/insular/src/site/components.rs:13; crates/insular-macros/src/codegen.rs:80

Group over-seven-parameter functions into a request struct (RUST-02) and delete or use dead code.

Acceptance: no `#[allow(` remains in crates/ production code and clippy stays silent without them.
