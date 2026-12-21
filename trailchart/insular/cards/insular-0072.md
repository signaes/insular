+++
id = "insular-0072"
title = "mrk-css 0.2.0: update Cargo.toml requirements and Cargo.lock"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-21T00:12:27Z"
+++

Migrate the insular workspace dependency on mrk-css from local 0.1.5 to published crates.io 0.2.0.

Tasks:
- Update root Cargo.toml `[workspace.dependencies]` `mrk-css` from `{ path = "../mrk-css", version = "0.1.5" }` to version 0.2.0. Since 0.2.0 is published on crates.io and Cargo.toml's own comment says to remove local mrk-* patches once published, remove the `mrk-css` path and the `[patch.crates-io] mrk-css = { path = "../mrk-css" }` entry; keep member crates using `workspace = true`.
- Check examples and member crates for direct mrk-css requirements (none expected beyond workspace).
- Update tracked Cargo.lock via `cargo update -p mrk-css` / `cargo check`; confirm `cargo tree -i mrk-css` resolves to crates.io 0.2.0 (not a local path) and its deps (tokens-color, color-gamut, tokens-length, mrk) resolve correctly.
- Do not remove other sibling patches (mrk, mrk-components) that are still unpublished.

## Done evidence

Updated workspace mrk-css requirement to crates.io 0.2.0, removed local path and [patch.crates-io] entry; cargo update/check locked mrk-css 0.2.0 from crates.io with tokens-color 0.1.5, color-gamut 0.1.1, tokens-length 0.2.0. Full scripts/check.sh exit 0.
