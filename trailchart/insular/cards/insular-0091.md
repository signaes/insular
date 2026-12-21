+++
id = "insular-0091"
title = "Fix insular crate packaging to include JS runtime/salt assets"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-21T08:48:43Z"
+++

Fix the crates.io packaging blocker: crates/insular/build.rs and include_str! read js/runtime and js/salt outside crates/insular, so cargo package --list omits them and the packaged crate cannot build. Move/embed JS assets inside the crate (or generate them into the crate), update build.rs/source paths and tests, verify cargo package --list and cargo publish --dry-run --allow-dirty --locked -p insular (and workspace checks).

## Done evidence

Moved js/runtime and js/salt under crates/insular/js; updated build.rs, include_str! paths, fixture tests, scripts/check.sh, .gitignore, README, docs/checks.md. cargo package --list -p insular includes all 105 JS files. Full ./scripts/check.sh exit 0 (fmt, clippy, tests, coverage, npm checks, e2e, smoke). cargo publish --dry-run without patches now fails only on unpublished insular-core; with local patches for insular-core/insular-macros it verifies successfully. Committed/pushed bc763cc.
