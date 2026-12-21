+++
id = "insular-0076"
title = "mrk-css 0.2.0 + mrk 0.11.1 + tokens-color 0.1.5: commit migration with evidence"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-21T00:12:27Z"
+++

After verification passes for the combined mrk-css 0.2.0, mrk 0.11.1, and tokens-color 0.1.5 migration (cards 0072-0080), ensure all migration cards have Done evidence and commit using the repository convention (do not rewrite history; never move/delete tags). Include Cargo.toml/Cargo.lock/source/docs/board updates in the commit and push if the repository workflow expects it. Record the commit hash and push result.

## Done evidence

Committed migration in 186eebe after GLM review (insular-0081) and H-1/nit fixes (insular-0083); full scripts/check.sh exit 0. Release bump/tag tracked in insular-0082.
