+++
id = "insular-0183"
title = "Close motion component SSR and diagnostics gaps"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-31T19:34:22Z"
+++

Follow-ups from the GLM review of insular-0169 (non-blocking notes):
- SSR `template/motion.rs` forwards every non-motion attribute while client `vdom.ts` `isForwardedMotionAttr` only forwards class/id/style/key/data-*/aria-*; `<motion as="a" href="/x">` SSRs with `href` but on hydration the client strips it (hydration mismatch). Either forward the same set on both sides or emit a located diagnostic for unsupported forwarded attributes; tests and docs.
- Builtin slot validation uses a fake `Span::new(0, 0)` (`analyze/slot.rs`), so unmatched named-slot errors on builtin components lack `file:line:col` (GEN-06). Thread the element span into validation and test source-located diagnostics.
- TSX motion-usage collection maps lowered-template analysis errors to `MotionUsage::default()` silently (`site/tsx/pipeline.rs`); propagate the diagnostic instead of silently ignoring it; test.
- Builtin motion alias registration lowercases `as` without `validate_tag_name`, so `as="foo bar"` registers an unreachable tag; validate alias tags like file imports and test.
- Check the motion budget paragraph in `docs/components.md` against current `check-size.sh`/PLAN budgets and fix any stale numbers.

Acceptance: tests for forwarding parity/diagnostic, slot spans, pipeline error propagation, alias validation; docs accurate; `./scripts/check.sh` green.

## Done evidence

Motion SSR whitelist parity + located attribute diagnostics, slot invocation spans, TSX analysis error propagation (with shared test_runner conversion), alias tag validation, docs/PLAN updated; check.sh green (100% lines/functions coverage, e2e green).
