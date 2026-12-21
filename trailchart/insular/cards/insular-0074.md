+++
id = "insular-0074"
title = "mrk-css 0.2.0: verify workspace dependents and dependency order"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-21T00:12:27Z"
+++

Verify all workspace dependents and sibling dependency ordering for mrk-css 0.2.0.

Tasks:
- Check every workspace member/dependent: insular-core, insular-macros, insular, insular-cli, insular-email, insular-lsp, examples/app, examples/backend-axum. Confirm no crate still pins 0.1.5/path and no duplicate mrk-css versions (`cargo tree --workspace -i mrk-css`, `cargo tree --duplicates`).
- Confirm crates.io 0.2.0 dependencies (tokens-color/color-gamut/tokens-length) are published/resolvable and note any sibling publish-order implications; update `research/unpublished-dependencies.md` with the new mrk-css 0.2.0 published status and any remaining blockers.
- If any sibling/local patch still redirects mrk-css, fix or document why.
- Record commands and findings.

## Done evidence

Verified workspace members/examples resolve mrk-css 0.2.0 from crates.io; no duplicate mrk-css; cargo tree shows only mrk 0.10.0 (mrk-css) + mrk 0.11.1 (insular) split; updated docs/checks.md duplicates and research/unpublished-dependencies.md. Full scripts/check.sh exit 0.
