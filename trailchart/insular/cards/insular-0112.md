+++
id = "insular-0112"
title = "Fix dev overlay showing undefined on SSE connection errors"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-22T20:49:26Z"
+++

Seen at http://127.0.0.1:4000: the dev server overlay showed the red "Build error" heading with the literal text "undefined".

Root cause: crates/insular-cli/src/dev/handlers.rs registers the overlay listener as `source.addEventListener('error', e => showError(e.data))`. The `error` event name is emitted both by the SSE stream's custom `event: error` (build failure payload) and by EventSource itself when the SSE connection drops or reconnects; native error events have `e.data === undefined`, so `showError(undefined)` renders "undefined". A transient SSE connection error therefore looks like a build failure.

Fix:
- Use a non-reserved SSE event name for build failures (e.g. `build-error` / `DevEvent::Error` -> `event: build-error`) and listen for that name in the overlay script.
- Do not call `showError` for native EventSource transport errors (ignore them, or handle reconnects without showing the build-error overlay).
- Guard the overlay against missing/non-string payloads so `undefined` can never be interpolated as a build error.
- Keep the real build-error path working: a failed rebuild still shows the error message; a later successful rebuild still clears the overlay.

Acceptance:
- Drop/close/restart the SSE connection while the page is open: no "Build error" overlay and no "undefined" text appears.
- Trigger a real build failure: the overlay appears with the actual error; fixing the build clears it.
- Update/add unit tests for the SSE serialization (`build-error` event) and overlay script listener; run the normal gate (`cargo test` / `scripts/check.sh`).

## Done evidence

Rename build-failure SSE event to build-error, ignore native transport errors, guard overlay payloads; unit and e2e tests plus gate green

## Done evidence

Dev overlay no longer treats SSE transport errors as build failures; real build errors still render and clear.

- **Implementation:** `crates/insular-cli/src/dev/handlers.rs` emits build failures as `event: build-error` (leaving EventSource's reserved `error` event to transport failures), the overlay script listens for `build-error`, installs a no-op `error` listener so native connection errors never call `showError`, and `showError` returns early for missing/empty/non-string payloads so `undefined` is never rendered. `reload` and `clear` behavior is unchanged.
- **Tests:** `crates/insular-cli/src/dev/tests.rs` covers SSE serialization (`event: build-error`, no `event: error`), the overlay listener wiring (build-error -> showError, error ignored), the payload guard, and clear handling; `js/e2e/tests/dev-overlay.spec.ts` verifies in Chromium and WebKit that aborted SSE connections show no overlay/undefined and that a `build-error` then `clear` sequence shows and removes the actual error.
- **Docs:** `crates/insular-cli/docs/dev.md` and `plan/cli.md` document the `reload`, `build-error`, and `clear` SSE events and the transport-error distinction.
- **Gate:** `./scripts/check.sh` serialized under `/tmp/insular-gate.lock` exited 0 (fmt, clippy workspace/server/email, workspace/server/email tests, docs, machete, audit, coverage line/function 100%, CLI builds/checks, JS runtime/salt/e2e checks with 119 passed/31 skipped, example site and scaffold smoke).
