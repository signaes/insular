+++
id = "insular-0059"
title = "M2/M3 Salt bridge target arrays and selector error logging"
state = "done"
owner = "fix-salt"
attempts = 1
created = "2026-12-19T09:32:29Z"
+++

Review findings M2/M3.

M2: js/salt/src/bridge-links.ts:14-22 + core.ts:49-50 restrict bridge config `target` to string via parseFields, discarding the whole config if an array target is used, while bridge.ts/targets.ts/request still support string arrays. Restore support for `string | string[]` in the bridge config parser (preferred), or document the narrowing in PLAN §11 and apply it uniformly; add table-driven regression tests.

M3: js/salt/src/targets.ts:21,30 and bridge-stream.ts:32-36 silently skip non-string selectors and swallow invalid CSS selector errors; sibling paths log via console.error. Add one clear console.error per skip branch and assert it in the table tests (GEN-06).

Regenerate js/salt/dist via cargo build -p insular if source changes; keep js/salt size budget (currently 26620/26624 raw, 11980/12288 gzip — trim compactly if needed, do not silently raise budget) and `npm run check` green.
