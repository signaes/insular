+++
id = "insular-0005"
title = "Add #![forbid(unsafe_code)] to insular-lsp and insular-cli (RUST-04)"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-18T17:00:38Z"
+++

insular-core, insular, insular-email and insular-macros already open with `#![forbid(unsafe_code)]`; crates/insular-lsp/src/lib.rs and crates/insular-cli/src/main.rs do not.

Add the attribute to both and confirm `cargo clippy --workspace --all-targets -- -D warnings` passes.
