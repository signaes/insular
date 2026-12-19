+++
id = "insular-0021"
title = "Research package build outputs and declarations for npm publishing"
state = "done"
owner = "npm-research"
attempts = 1
created = "2026-12-18T17:08:44Z"
+++

Goal: decide what each published TypeScript package contains and how it is built.

Research and weigh:
- Source vs built distribution: compiled ESM JS + `.d.ts` declarations vs shipping `.ts` source; `exports` map, `types`, `files` allowlist, `sideEffects`, source maps.
- Build toolchain consistent with TS-10 (Vite/Rolldown/Oxc/Vitest) and how to generate declarations.
- Browser/Node targets, minification vs readable output, and keeping the existing check-size budgets meaningful.
- How the existing `js/runtime/dist` and `js/salt/dist` artifacts relate to published output, and whether generated files stay committed.
- Package smoke tests via `npm pack`, install into a clean fixture and import from a consumer app.

Deliverable: a written design with the exact package.json shape, build command, outputs and smoke-test plan, plus follow-up implementation cards.
