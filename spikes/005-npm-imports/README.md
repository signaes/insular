# 005: npm imports in TSX components with environment boundaries

## Question

Can TSX components import npm packages cleanly through the oxc lowering + Node/Deno runtime path, while a build-time boundary check rejects imports that are not browser-island safe (Node built-ins, side-effect-only modules)?

## Approach

- `StatusRow.tsx` now imports `clsx` (pinned 2.1.1 in `package.json`, lockfile committed) and builds its class strings through it.
- oxc lowering (spike 003 binary) emits ESM keeping `from "clsx"`; Node resolves it from `node_modules`, Deno via `deno.json` `nodeModulesDir: auto` (the spike 004 adapter now passes the nearest `deno.json` config when invoking Deno).
- `spike-oxc-lower --check-imports <files>` parses each TSX/TS with oxc and rejects non-browser-safe imports: `node:` specifiers / Node built-in roots and side-effect-only imports (`import "x"`), while allowing bare npm specifiers, relative modules and type-only imports.
- Type/lint gates: `tsrs` resolves `clsx` types, `oxlint --type-aware --type-check` passes.

Run: `./run.sh` in this directory.

## Verdict: VALIDATED

- oxc lowering keeps the npm specifier and the component renders the same 4 matrix cells (matching spike-001 references) under Node and Deno via the spike 004 adapter.
- Import boundary checker accepts `clsx` + `./runtime`, rejects `type-negatives/BadNodeImport.tsx` (`node:fs`) and `type-negatives/BadSideEffect.tsx` (`import "./polyfill.js"`).
- Build-only vs browser-island split stays a policy question: the checker currently enforces "browser-safe imports only" for component modules; a build-only marker/lane can be added when the bundle split lands (card 0151).
