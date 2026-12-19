+++
id = "insular-0029"
title = "Add table-driven exhaustive tests for js/runtime functions (GEN-07 / TS-07)"
state = "done"
owner = "ts-tests-runtime"
attempts = 1
created = "2026-12-18T17:37:51Z"
+++

GEN-07 and TS-07 require behaviour tests walked as a table: every accepted input shape and every rejected one, one named case per rule, with adversarial inputs.

Current js/runtime has 39 unit tests but zero table-driven (`test.each`/`describe.each`) cases; coverage of every function/rule and input/output combination is not demonstrated.

Convert and extend tests using Vitest `test.each` tables covering every exported function and rule in js/runtime/src: vdom.ts (`h`, `text`, `raw`, `concat`, `attrValue`, normalisation), expr.ts (`get`, `truthy`, `coalesce`, `or`, `and`, `not`, comparisons, `toList`, `equal`), diffpatch.ts (`create`, `patch` for text/raw/element, tag swap, attrs, children, listeners, keys if supported), island.ts (event helpers, `on` overloads/errors, `interval`, `animationFrame`, `focus`, `batch`, `task`, `emit`, `createIsland`, `parseIslandProps`, `mountAll`, `mountNew`). Include null/undefined/NaN/empty/wrong-type/hostile JSON cases. No network.

Acceptance: table-driven tests exist for every exported function and documented rule; `npm run check` in js/runtime passes (typecheck, lint, format, tests, size).
