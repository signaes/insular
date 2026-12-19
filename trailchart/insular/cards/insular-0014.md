+++
id = "insular-0014"
title = "Remove `as unknown as` casts and audit TypeScript escape hatches (TS-01 / TS-02)"
state = "done"
owner = "ts-source"
attempts = 1
created = "2026-12-18T17:06:18Z"
+++

TS-01/TS-02 forbid suppressing types with `any`, `as unknown as` or `@ts-expect-error` unless a comment names the reason.

Current escape hatches in production code:
- js/salt/src/bridge-links.ts:103 — `formData as unknown as Record<string, string>`
- js/salt/src/targets.ts:73 — `globalThis as unknown as Record<string, unknown>`

Replace them with guards/narrowing (or a small helper that reads the value), and audit the remaining TypeScript for non-null assertions and `any`. `strict: true` is already set in all three tsconfigs.

Acceptance: no unexplained `as unknown as`, `any` or non-null assertion remains in js/*/src.
