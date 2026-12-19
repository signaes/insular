+++
id = "insular-0030"
title = "Add table-driven exhaustive tests for js/salt functions (GEN-07 / TS-07)"
state = "done"
owner = "ts-tests-salt"
attempts = 1
created = "2026-12-18T17:37:51Z"
+++

GEN-07 and TS-07 require behaviour tests walked as a table: every accepted input shape and every rejected one, one named case per rule, with adversarial inputs.

Current js/salt has 53 unit tests but zero table-driven (`test.each`/`describe.each`) cases; coverage of every function/rule and input/output combination is not demonstrated.

Convert and extend tests using Vitest `test.each` tables covering every exported function and rule in js/salt/src: core.ts (`fail`, `isObject`, `parseObject`, `parseFields`, `mount` binding parsing/handlers/registry), bridge.ts (`bridgeRequest`), bridge-links.ts (`parseBridgeConfig`, `mountBridgeLinks`), bridge-stream.ts (`parseStreamMessage`, `mountBridgeStreams`), targets.ts (`queryTargets`, `resolveTargets`), scopes.ts and scopes/* resolvers, filters/keyboard.ts (`matches`), modifiers/*, actions/* (including `parseRequestOptions` and all actions), view-transitions.ts (`withViewTransition`). Include malformed/empty/wrong-shape/hostile JSON and missing-API cases. No network.

Acceptance: table-driven tests exist for every exported function and documented rule; `npm run check` in js/salt passes (typecheck, lint, format, tests, size budget).
