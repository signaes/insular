+++
id = "insular-0004"
title = "Replace Result<T, String> with typed errors in insular-cli (RUST-03)"
state = "done"
owner = "rust-errors"
attempts = 1
created = "2026-12-18T17:00:38Z"
+++

RUST-03 forbids `Result<T, String>`: it erases context and breaks `?` at a typed or anyhow edge.

Current occurrences include crates/insular-cli/src/add.rs, health.rs, convert_cmd.rs, dir.rs, generate.rs, update.rs, package.rs, clone.rs and lock.rs.

Introduce one CLI error enum (thiserror or a hand-written Display + Error that keeps the source), convert the domain functions to `Result<T, CliError>`, and keep anyhow only at the binary edge if needed.

Acceptance: `grep -rn 'Result<[^>]*, String>' crates` returns no production hits and the error messages still name the failing field/path.
