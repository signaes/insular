+++
id = "insular-0032"
title = "Fix salt edge cases found by exhaustive table tests (GEN-02 / GEN-06 / TS-03)"
state = "done"
owner = "ts-tests-salt"
attempts = 1
created = "2026-12-18T18:01:15Z"
+++

Follow-up from insular-0030 table-driven tests. Potential bugs/gaps to fix with table-driven regression tests:

- `resolveTargets`/`queryTargets` do not validate non-string target values (hostile JSON object/number) and can throw from querySelectorAll instead of returning [].
- `mountBridgeLinks` `resolveUrl` can throw on malformed href (e.g. `http://[`) before `isSameOrigin`'s catch.
- `parseRequestOptions` short-circuits on field errors before validating headers; GEN-06 requires reporting every problem in one pass (collect field + header errors).
- `bridge-stream` invalid CSS selector targets can throw in a real DOM; handle gracefully.
- `bridge-links` fallback when global `location` is absent is uncovered.

Add table-driven tests for each accepted/rejected input and fix the behavior. Keep the js/salt size budget (26453/11933 vs 26624/12288) and `npm run check` green.

Acceptance: all listed edge cases have regression tests and no longer throw on hostile input.

Note (2026-12-19): the size numbers above were stale after later changes (26620/11980 with 4 bytes raw headroom, while committed HEAD dist totals 25095 raw). After insular-0059/0066 the salt bundle is 26306 raw / 12257 gzip against budgets 26624/12288 (318 raw, 31 gzip headroom), with `npm run check` green.
