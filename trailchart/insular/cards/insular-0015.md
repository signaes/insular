+++
id = "insular-0015"
title = "Parse external JSON through validated boundary parsers (TS-03)"
state = "done"
owner = "ts-source"
attempts = 1
created = "2026-12-18T17:06:18Z"
+++

TS-03: JSON, environment values and user input start as `unknown` and become typed through one parser that validates every field and returns a typed error; no `as` casts on external data.

Current raw `JSON.parse(...) as ...` casts:
- js/runtime/src/island.ts:293 — props JSON
- js/salt/src/bridge-stream.ts:34 — `StreamMessage`
- js/salt/src/core.ts:59 — salt config
- js/salt/src/actions/request.ts:25 — `RequestOptions`
- js/salt/src/bridge-links.ts:30 — `BridgeConfig`

Introduce boundary parsers that validate fields and return a typed result (discriminated union per TS-04 where failure is possible), and use them at each call site.

Acceptance: no `JSON.parse` result is cast with `as`; malformed JSON is reported instead of producing an invalid typed object.
