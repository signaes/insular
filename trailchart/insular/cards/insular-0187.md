+++
id = "insular-0187"
title = "Restore user docs dropped by batch merges (GLM review failures 0178/0180/0181)"
state = "done"
owner = "pi"
attempts = 1
created = "2026-12-31T22:15:27Z"
+++

Fix the blocking GLM review failures for insular-0178, insular-0180 and insular-0181 (all documentation regressions from batch merge-conflict resolutions), plus restore the collateral doc loss noted in the passing reviews for insular-0165 and insular-0182.

Lost content to restore while preserving later docs additions (0181/0183/0184/0157/0168):
- crates/insular-cli/docs/islands.md:
  - element-root requirement + wrapper-free range-marker paragraph and file:line:col diagnostic (from insular-0178 / merge 0a34389);
  - island asset-graph planning paragraph and BuildReport.islands note (from insular-0165 / merge e729683);
  - "Browser baseline" section (native ES modules, ES2022 Object.hasOwn, supported browser versions) (from insular-0182 / merge 8024570).
- crates/insular-cli/docs/components.md:
  - range-root contract paragraph: per-parent marker scanning, stamped-root filtering, reads across range vs setAttribute on primary root (from insular-0178);
  - class-map object own-properties sentence including "__proto__"; extended style-object rejection list (ternary/&&/||/??/nested/local); "Object and array attributes" sorted-key JSON bullet; "Braces in strings" bullet; "False children" bullet (from insular-0180);
  - host-mounted TSX autoMount root/fallback/malformed-props paragraph + ES2022 browser baseline pointer; updated-cleanup stack paragraph; CustomEvent-only detail + salt-reserved event paragraphs (from insular-0182).
- Do not regress later additions: nested islands and swaps, VNode identity/state ownership/recursive forwarding, transition effect cleanup, motion SSR forwarding/diagnostics, TSX Rust-only toolchain, MDX interop, current runtime sizes/budgets.
- Also tidy review-flagged docs issues: move the PLAN §11 table-terminating divider below rows 203-208 so they render inside the decisions table, and update stale "PLAN §14" references in research/tsx-rust-toolchain.md to the dependency allowlist in plan/architecture.md.

Acceptance:
- All restored paragraphs/bullets present and consistent with current implementation; no duplicate sections; later card content intact.
- PLAN rows/claims for 196-199 and 208 are true again; docs link/formatting valid.
- ./scripts/check.sh green.
- GLM re-reviews for insular-0178, insular-0180 and insular-0181 pass (read-only follow-up round after this blocking-defect fix).

## Done evidence

Restored lost docs and fixed ledger/research refs
