+++
id = "insular-0130"
title = "GLM review of components in markdown (insular-0129)"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-25T16:30:44Z"
+++

Read-only GLM review of the insular-0129 commits against the card's Scope and Done-when. Report blocking defects with file:line, should-fix items, and a verdict PASS or FAIL.

## Done evidence

GLM review round 3 returned VERDICT: PASS. B2 confirmed fixed: <pre>/<code> descendants are literal (no interpolation, prop checking, or component expansion) across site render, insular check, and ViewEngine; B1 stays fixed; round-2 should-fix items verified (docs, PLAN decision 163 note, dedupe comment + HTML+HTML test, shared orphan-slot constant, multi-line tag hint). Remaining should-fix items (non-blocking): state literal-code scope for all templates in PLAN/docs and add page-level test; literal <slot>/<template slot> inside raw code is dropped/loses attributes in render; collection body_html remains unexpanded; markdown docs should say <pre>/<code> content (not attributes) is literal; add end-to-end test for no component expansion in code; commit board state/cards; append rather than edit decision 163; invariant 1 wording; script/style text still interpolated.
