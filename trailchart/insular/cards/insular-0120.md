+++
id = "insular-0120"
title = "Escape build errors in the dev overlay"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-24T15:43:02Z"
+++

HTML-05. crates/insular-cli/src/dev/handlers.rs:71: the overlay script concatenates the build error string html directly into overlay.innerHTML. Build errors include user-controlled template text (unknown tags, expressions, paths), so a malformed template can inject HTML/script into the dev page. Conforming: build the overlay with DOM nodes and set the error text with textContent, or escape &, <, >, quotes before innerHTML; only an explicitly named raw path may bypass escaping. Verify with a dev handler test asserting a build error containing <img onerror=...> is rendered as text; run cargo test -p insular-cli --features server.

## Done evidence

Escape dev overlay build errors with DOM textContent

- **Implementation:** `crates/insular-cli/src/dev/handlers.rs` replaces the `innerHTML` string concatenation in `OVERLAY_SCRIPT` with DOM node construction: `createErrorPanel` builds the heading and a `<pre>` body, assigns `'Build error'` and the SSE payload through `textContent`, and `showError` clears and appends the panel. The `build-error`, `error`, `reload`, and `clear` listeners and overlay removal flow are unchanged; no `innerHTML` remains in the script.
- **Tests:** `crates/insular-cli/src/dev/tests.rs` adds `dev_handler_renders_hostile_build_error_as_text`, which feeds `<img src=x onerror="window.__overlayXss = true">` through `DevEvent::Error`/SSE and asserts the script renders payloads with `textContent` and contains no `innerHTML`; the existing payload guard test now checks the `message` parameter. `js/e2e/tests/dev-overlay.spec.ts` adds a Chromium/WebKit test that serves the hostile payload as a `build-error` event and asserts the overlay shows it literally, inserts no `img`, and does not execute the handler; the real show/clear test remains green.
- **Docs:** `crates/insular-cli/docs/dev.md` and `plan/cli.md` document that the dev overlay writes diagnostics with DOM `textContent` so template text is never parsed as HTML.
- **Gate:** `./scripts/check.sh` serialized under `/tmp/insular-gate.lock` exited 0 (fmt, clippy workspace/server/email, workspace/server/email tests, docs, machete, audit, coverage 100% lines/functions, CLI builds/checks, runtime/salt/e2e checks with 121 passed/31 skipped, example site and scaffold smoke).
