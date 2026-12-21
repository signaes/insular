+++
id = "insular-0080"
title = "mrk 0.11.1 + tokens-color 0.1.5: verify workspace/sibling dependency order"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-21T00:14:44Z"
+++

Verify dependency order and compatibility across the insular workspace and sibling path crates after switching to published mrk 0.11.1, mrk-css 0.2.0, and tokens-color 0.1.5.

Tasks:
- Check every workspace member/example (insular-core, insular-macros, insular, insular-cli, insular-email, insular-lsp, examples/app, examples/backend-axum) resolves the intended versions; run `cargo tree --workspace -i mrk`, `cargo tree --workspace -i mrk-css`, `cargo tree --workspace -i tokens-color`, and `cargo tree --duplicates`.
- Inspect sibling path crates (`../mrk-html`, `../mrk-components`, `../mrk-css`) requirements: crates.io mrk-css 0.2.0 depends on mrk ^0.10 while insular targets mrk 0.11.1; determine whether duplicate mrk versions are acceptable, whether sibling crates need version/requirement updates, and whether any path/patch must remain.
- Update `research/unpublished-dependencies.md` with current publish status/order and remaining blockers; create follow-up cards if sibling crates need separate migration.
- Record commands/findings; do not silently ignore duplicate versions.

## Done evidence

Verified workspace/sibling dependency order: insular/mrk-html/mrk-components use crates.io mrk 0.11.1; mrk-css 0.2.0 pulls mrk 0.10.0 transitively; tokens-color 0.1.5 from crates.io; updated research/unpublished-dependencies.md (2026-12-21 update) and docs/checks.md duplicates; sibling mrk-html/mrk-components working trees updated but not committed. Full scripts/check.sh exit 0.
