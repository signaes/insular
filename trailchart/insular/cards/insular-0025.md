+++
id = "insular-0025"
title = "Reduce js/salt size below budget after TS boundary parsers (TS-03)"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-18T17:29:50Z"
+++

Follow-up from insular-0013/0015: js/salt `npm run check` now fails check-size at 29606 raw / 13408 gzip against budgets 26624 / 12288, after the validated JSON boundary parsers from insular-0015.

Reduce the salt code size so the existing budget passes (preferred), or if the budget is intentionally changed, document the reason and the measured numbers. Do not silently weaken the budget.

Acceptance: `npm run check` passes in js/salt with the existing size budget.

Note (2026-12-19): the 29606/13408 numbers above were the pre-fix failure. After insular-0059/0066 the salt bundle is 26306 raw / 12257 gzip against 26624/12288 (318 raw, 31 gzip headroom); committed HEAD dist totals 25095 raw vs 26306 working-tree dist, so committed dist was stale by 1211 raw bytes before the regenerated dist is committed.
