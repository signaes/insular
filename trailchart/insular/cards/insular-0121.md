+++
id = "insular-0121"
title = "Validate salt action arguments at the boundary"
state = "idle"
created = "2026-12-24T15:43:02Z"
+++

TS-03, TS-02. crates/insular/js/salt/src/actions/add-class.ts:15, remove-class.ts:15, toggle.ts:15, get.ts:15, get-component.ts:16, post.ts:18, post-component.ts:19, put-component.ts:19, hide.ts:15, show.ts:15, send.ts:17: each action casts args (unknown[], parsed from the salt binding JSON) to a tuple with as, without checking that required url/className/kind values are strings or that lengths are valid. Invalid bindings reach DOM APIs with undefined/non-string values instead of a clear error. Conforming: narrow each arg with typeof/array checks and log or return a typed parse error naming the action and bad argument; avoid as casts on external data. Verify with table-driven Vitest cases passing wrong types/missing args for every action; run npm run check in crates/insular/js/salt.
