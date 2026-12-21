+++
id = "insular-0077"
title = "mrk 0.11.1: update Cargo.toml requirement and Cargo.lock (crates.io)"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-21T00:14:44Z"
+++

Update insular's workspace dependency on mrk from local 0.10 to published crates.io 0.11.1.

Tasks:
- Update root Cargo.toml `[workspace.dependencies]` `mrk = { path = "../mrk", version = "0.10" }` to version 0.11.1. Since 0.11.1 is published on crates.io, remove the local path and `[patch.crates-io] mrk = { path = "../mrk" }`; member crates keep `mrk = { workspace = true }`.
- Update tracked Cargo.lock via `cargo update -p mrk` / `cargo check`; verify `cargo tree -i mrk` resolves insular's mrk to crates.io 0.11.1 (and record any duplicate 0.10 version needed by other crates, if any).
- Do not touch other sibling patches except as required by card 0080 dependency-order findings.

## Done evidence

Updated workspace mrk requirement to crates.io 0.11.1, removed local path and [patch.crates-io] entry; Cargo.lock resolves mrk 0.11.1 (plus mrk 0.10.0 transitively via mrk-css 0.2.0). Updated sibling mrk-html/mrk-components requirements to registry mrk 0.11.1. Full scripts/check.sh exit 0.
