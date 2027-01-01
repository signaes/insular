+++
id = "insular-0121"
title = "Validate salt action arguments at the boundary"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-24T15:43:02Z"
+++

TS-03, TS-02. crates/insular/js/salt/src/actions/add-class.ts:15, remove-class.ts:15, toggle.ts:15, get.ts:15, get-component.ts:16, post.ts:18, post-component.ts:19, put-component.ts:19, hide.ts:15, show.ts:15, send.ts:17: each action casts args (unknown[], parsed from the salt binding JSON) to a tuple with as, without checking that required url/className/kind values are strings or that lengths are valid. Invalid bindings reach DOM APIs with undefined/non-string values instead of a clear error. Conforming: narrow each arg with typeof/array checks and log or return a typed parse error naming the action and bad argument; avoid as casts on external data. Verify with table-driven Vitest cases passing wrong types/missing args for every action; run npm run check in crates/insular/js/salt.

## Done evidence

Implemented boundary validation for salt action arguments in `crates/insular/js/salt`:

- Added shared typed parsers in `src/core.ts` (`isScopeTarget`, `readStringArg`, `readNonEmptyStringArg`, `readOptionalStringArg`, `readRequiredTargetArg`, `readOptionalTargetArg`, `logActionError`) and moved `isScopeTarget` there from `src/targets.ts`.
- Removed all `as` tuple casts on external binding arguments from `src/actions/add-class.ts`, `remove-class.ts`, `toggle.ts`, `get.ts`, `get-component.ts`, `post.ts`, `post-component.ts`, `put-component.ts`, `hide.ts`, `show.ts`, `send.ts`, `set-attr.ts`, `toggle-exclusive.ts`.
- Added `parseBridgeActionArgs` in `src/bridge.ts` so bridge actions validate `url` (non-empty string), optional `target` (selector string, string array, scope target, or omitted), and optional `swap` (string) before any fetch.
- Invalid bindings log one `insular: <action>: ...` error naming the action and every bad argument and perform no DOM mutation, fetch, or event dispatch; missing required arguments and empty `url`/`className`/`kind` are rejected. `toggle-exclusive` preserves its existing behavior of still toggling the item when only `group` is invalid.
- Rebuilt `dist/` through `crates/insular/build.rs` (`cargo build -p insular`); worst-case salt footprint is 21,528 B raw / 11,218 B gzip, so the salt size budget in `scripts/check-size.sh` moved to 22 KiB / 12 KiB and is recorded in PLAN §11 decision 216.
- Added table-driven Vitest coverage in `tests/action_args_test.ts` (52 cases: wrong types, missing args, empty strings, mixed target arrays for every listed action, bridge no-fetch/no-mutation checks, grouped error reporting) and parser-helper matrices in `tests/args_test.ts` (693 salt tests total).
- Updated user docs (`crates/insular-cli/docs/salt.md`, argument validation section) and `plan/salt.md` (validation contract and current size budget).

Gate: full `./scripts/check.sh` passed under the shared lock (fmt, clippy with server/email features, workspace/server/email tests, doc, machete, audit, 100% line/function coverage, CSS, runtime/salt/e2e JS checks, example site check, `insular new`/`check`/`build` smoke). `npm run check` in `crates/insular/js/salt` passed: 15 files, 693 tests, typecheck/lint/format, size OK.
