+++
id = "insular-0182"
title = "Fix lifecycle/event runtime notes and TSX state-seeding docs"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-31T19:34:22Z"
+++

Follow-ups from the GLM reviews of insular-0170 and insular-0173 (non-blocking notes):
- `componentEventMessage` uses `"detail" in event`, which is true for every UIEvent-derived native event in browsers (`detail` defaults to 0), so declared native events pass `arg: 0` instead of no argument. Only pass `arg` for custom events (`CustomEvent`/detail genuinely present) or an explicit event-detail contract; add tests with a native-like event carrying `detail: 0` and with a `CustomEvent`.
- Re-entrant dispatch inside an `updated` hook can clobber the nested cleanup when the outer `updated` assignment overwrites `updateCleanup` in both `island.ts` and `component.ts`; keep nested cleanups (cleanup stack/latest-safe handling) with a test.
- Salt-set event names (`click`, `input`, `change`, `keydown`, `submit`) declared in a component's `events` manifest pass validation and double-dispatch with salt listeners; reject them with a located diagnostic and tests/docs.
- Restore the `autoMountTsxIslands` JSDoc mention that roots are looked up by `data-insular-component="<name>"`; log malformed island props in `autoMountTsxIslands` consistently with `mountOne` (or document the silent fallback); add tests.
- Document the `Object.hasOwn` (ES2022) browser baseline requirement and verify an empty `data-insular-props` attribute does not shadow a populated `data-props` (test).

Acceptance: behavior covered by tests, docs/PLAN accurate, `./scripts/check.sh` green.

## Done evidence

Fixed CustomEvent-only detail arg, updated cleanup stack in island/component, manifest salt-event rejection with located diagnostics, autoMount JSDoc/data-props fallback and logged malformed props, ES2022 Object.hasOwn docs; runtime tests 639, full ./scripts/check.sh green with 100% lines/functions coverage.
