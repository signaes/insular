+++
id = "insular-0013"
title = "Add Oxlint and Oxfmt to a single TypeScript gate (TS-01 / TS-10)"
state = "done"
owner = "ts-gate"
attempts = 1
created = "2026-12-18T17:06:18Z"
+++

TS-01 and TS-10 require one gate: `tsc --noEmit`, `oxlint`, `oxfmt --check` and `vitest run`, wrapped in one script in package.json and run before every commit, using the VoidZero toolchain (Vite/Vitest/Rolldown/Oxc).

Current state: js/runtime/package.json, js/salt/package.json and js/e2e/package.json expose only `test`, `typecheck` and (runtime/salt) `check-size`; scripts/check.sh runs typecheck, test and check-size but no linter or formatter. No oxlint or oxfmt dependency is configured.

Add oxlint and oxfmt with exact pins (TS-08), add a single `check` script per package (and a root entry point if useful), wire it into scripts/check.sh, and fix the findings it reports.

Acceptance: `npm run check` runs types, lint, format check and tests; scripts/check.sh runs the same gate.
