+++
id = "insular-0066"
title = "L4 Fix salt/runtime review low findings"
state = "done"
owner = "fix-salt"
attempts = 1
created = "2026-12-19T09:32:30Z"
+++

Review low finding L4.
- Restore key TSDoc/why comments removed from js/salt/src (including the SSE reconnect why in bridge-stream.ts:90 and public API docs); keep within salt size budget or trim elsewhere compactly (do not silently raise budget).
- Replace re-introduced `as string` casts in js/salt/src/actions/request.ts:44-46 with guards.
- Use Object.hasOwn (or equivalent) for prototype-safe registry lookups in js/salt/src/core.ts:122,135.
- Remove dead assertThrows helper in js/runtime/tests/assert.ts:43-51 (or test/use it properly).
- Update stale numbers in card insular-0032 (salt size) and insular-0025 if applicable; note salt raw headroom (4 bytes) and committed dist size discrepancy (25095 raw at HEAD) in the card/report.
- Check removed published methods BuiltinDir::path / EmailTemplate::builtins_path is handled by card 0067 (email API).
Verify js/runtime and js/salt npm run check green (size budget), regenerate dist if source changes, and workspace tests green.
