+++
id = "insular-0181"
title = "Fix transition effect runtime edge cases"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-31T19:34:22Z"
+++

Follow-ups from the GLM review of insular-0174 (non-blocking notes):
- Reduced-motion `after` in `runIslandEvent` dispatches the follow-up synchronously; a self-rescheduling transition (e.g. `tick` -> `after(ms, tick)`) recurses without bound and overflows the stack. Dispatch reduced-motion follow-ups asynchronously (microtask/timer zero) with cleanup/cancel semantics; add a test proving a self-rescheduling transition terminates/cancels.
- `history` effect calls `updateHistoryUrl` (`bridge.ts`) unguarded; `pushState`/`replaceState` throw `SecurityError` on cross-origin URLs and abort effect execution. Catch and report/log without crashing; add test.
- `createIsland`/`mountTsxWithRange` call `clearPending()` on every `send`, even messages that run no transition or a no-op update; an unrelated listener/interval message cancels a pending `after`/`animationend` cleanup from a previous effect. Clear pending effects only when the update actually transitions/changes model (preserve pending effects for no-op messages) while still cleaning up on superseding transitions/unmount; tests for a timer surviving a no-op message and being cleared on unmount.
- Multi-select/repeated form field names are inherently limited by the record-encoded bridge body (`readFormFields` takes one value per name); document the limitation or extend bridge form encoding to repeated keys if simple, with tests. Also make `fieldDisabled`/checked guards robust against truthy non-boolean properties if practical.

Acceptance: tests for reduced-motion loop, history failure isolation, pending-cleanup retention; docs/PLAN updated; `./scripts/check.sh` green.

## Done evidence

Reduced-motion after/animationend now zero-delay timers with cleanup; updateHistoryUrl catches and logs SecurityError; no-op messages preserve pending timers on both mount paths while unmount/superseding transitions clear; form bridge encodes repeated/multi-select fields and boolean guards reject non-boolean props. Full scripts/check.sh green (634 runtime tests, 100% lines/functions, size budgets updated, e2e 115 passed).
