+++
id = "insular-0178"
title = "Harden wrapper-free range island markers and edge cases"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-31T19:34:22Z"
+++

Follow-ups from the GLM re-review of insular-0172 (non-blocking notes):
- `collectIslandRanges` filters roots with `getAttribute("data-insular-island") !== ""`, which is true when the attribute is absent (`null !== ""`). Use a non-null/non-empty check and add a test with an unstamped element inside markers.
- Stray/unbalanced `<!--/insular-island-->` markers can pop a pending start and discard it on parent mismatch. Only pop matching start/parent pairs and keep scanning safely; tests for unbalanced/nested marker pairs.
- A marker range with no stamped element root (text-only or empty render) never mounts because island name/props only come from element attributes (`component.rs` `apply_island` stamps elements only). Either support root-free islands by encoding metadata on the markers (or equivalent) or report a located build diagnostic for an island component whose lowered template has no element root instead of silently omitting it; tests for the chosen path. Update docs/PLAN.
- `createRangeRoot.setAttribute` writes only the first range element; document the range-root contract or make attribute writes consistent; test.
- Range membership (`rangeContains`) scans nodes per event; optimize only if it stays simple, otherwise leave and note.

Acceptance: edge cases covered by tests without weakening gates; no silent drift; docs/PLAN accurate; `./scripts/check.sh` green.

## Done evidence

Harden range islands: src island.ts non-null stamped-root filter, per-parent marker pairing, range-root setAttribute contract; component.rs element-root diagnostic for text/empty island templates; runtime island/component tests, core analyzer and site build tests; docs/PLAN updated; ./scripts/check.sh exit 0 (coverage gate, runtime 636 tests, e2e 115 passed, sizes within budgets)
