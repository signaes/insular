+++
id = "insular-0038"
title = "T24.4 Split cli/add.rs into modules"
state = "done"
owner = "mod-cli"
attempts = 1
created = "2026-12-18T18:19:30Z"
+++

Part of insular-0001 / PLAN.md M24 T24.4.

Split crates/insular-cli/src/add.rs (1574 lines) into modules: add/mod.rs, add/source.rs, add/fetch.rs, add/install.rs, add/lock.rs (adjust to actual seams). Purely structural: preserve behavior and tests; add command tests pass.

Acceptance: each module under 200 lines unless a documented seam justifies it; cargo fmt/clippy/test workspace green.

Note (2026-12-19, fix-cli): not purely structural. The split unified `add` component hashing with `package` to a single SHA-256 hex digest (previously `add` double-hashed), recorded in PLAN.md §11 row 145. Old lock hashes from CLI ≤0.4.3 fail re-verification under manifest version 1.
