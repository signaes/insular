+++
id = "insular-0200"
title = "Update mrk-css to 0.3.1 and prepare 0.6.0-alpha.15 release"
state = "done"
owner = "pi"
attempts = 1
created = "2027-01-01T20:57:00Z"
+++

Update the workspace mrk-css dependency from 0.3.0 to 0.3.1 and prepare/cut the 0.6.0-alpha.15 release.

mrk-css 0.3.1 (published 2027-01-01) includes the declaration-block parser fix: a declaration block's final declaration may omit the trailing semicolon (the closing brace ends it) and malformed CSS still returns ParseError; transitive dependencies are unchanged (color-gamut ^0.1.1, mrk ^0.11, tokens-color ^0.1.5, tokens-length ^0.2.0).

Scope:
- Cargo.toml workspace requirement mrk-css = "0.3.1"; update Cargo.lock; confirm no new duplicates/transitive changes (docs/checks.md duplicate list only if changed); update PLAN.md §11 decision row (mrk-css 0.3.1) and plan/architecture.md allowlist if needed.
- Add a regression test covering the 0.3.1 parser behavior where insular uses mrk-css (CSS validation/scoping): a declaration block without a trailing semicolon parses, and malformed CSS returns a ParseError diagnostic without panicking.
- Run the full ./scripts/check.sh gate green.
- Release prep: bump active version references from 0.6.0-alpha.14 to 0.6.0-alpha.15 (Cargo.toml/Cargo.lock workspace+internal crate versions, README.md, crates/*/README.md, crates/insular-cli/docs install snippets, PLAN.md status header/revision), preserving historical alpha.14 references in CHANGELOG/research/cards; add the 0.6.0-alpha.15 CHANGELOG section summarizing the mrk-css 0.3.1 update.
- After merge and merged-main gate green: tag v0.6.0-alpha.15 (annotated "insular 0.6.0-alpha.15"), push main and tag to origin and gitlab, cargo publish the six crates in dependency order (insular-core, insular-macros, insular, insular-email, insular-lsp, insular-cli), record results in Done evidence.

## Done evidence

mrk-css 0.3.1 bump, CSS parser regression tests, 0.6.0-alpha.15 version/CHANGELOG/PLAN prep, full gate green

Release completed: annotated tag v0.6.0-alpha.15 created on d4842d8 (merged main after full ./scripts/check.sh exit 0) and pushed to origin and gitlab remotes; six crates published at 0.6.0-alpha.15 on crates.io in dependency order (insular-core, insular-macros, insular, insular-email, insular-lsp, insular-cli) with cargo publish verification green.
