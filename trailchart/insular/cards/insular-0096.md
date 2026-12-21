+++
id = "insular-0096"
title = "Review and fix remaining dependency duplication"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-21T09:07:59Z"
+++

Inspect cargo tree --workspace --duplicates after mrk-css 0.2.1. Document or fix any remaining splits (bitflags, hashbrown, miniz_oxide, syn, etc.) where practical; update docs/checks.md and PLAN decisions. Do not force incompatible upstream pins just to silence duplicates; record blockers.

## Done evidence

Reviewed all six remaining duplicate-version splits via cargo tree --workspace --duplicates and cargo update --dry-run. No practical in-semver fixes: oxc_* pinned, tower-lsp 0.20/lsp-types 0.94, serde_yaml/design-md transitive, upstream syn 2 vs 3 proc macros; ureq 2->3 major migration deferred. Updated docs/checks.md with accurate blockers and PLAN decision 156.
