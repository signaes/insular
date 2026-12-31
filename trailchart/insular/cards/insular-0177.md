+++
id = "insular-0177"
title = "Optimize shipped island runtime size"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-31T18:24:01Z"
+++

The browser island runtime now measures 74,576 B raw / 22,196 B gzip across the 12 modules copied to `islands/` (budget 73 KiB raw / 22 KiB gzip), up from 41,437 B raw / 13,473 B gzip before the TSX binding/effects/VNode/lifecycle/motion work; the separate motion bundle adds 20,958 B raw / 6,811 B gzip. That is a lot of shipped client JavaScript for code that is compiled at build time from TypeScript and embedded by Rust. Audit and reduce it without changing behavior, determinism, or the existing page/asset contract.

Context:
- `crates/insular/build.rs` transpiles `js/runtime/src/*.ts` to unminified `dist/*.js` with oxc (JSDoc/comments and formatting survive, see `dist/component.js` 14,388 B raw, `dist/diffpatch.js` 15,413 B, `dist/island.js` 13,884 B, `dist/vdom.js` 9,535 B, `dist/expr.js` 5,350 B, `dist/focus.js` 3,912 B, `dist/bridge.js` 3,793 B, `dist/drag.js` 2,610 B, `dist/effects.js` 2,254 B, `dist/events.js` 1,955 B, `dist/channel.js` 997 B, `dist/runtime.js` 485 B).
- `dist/runtime.js` is a barrel `export * from` every module; pages map `@insular/runtime` to `/islands/runtime.js` and `RUNTIME_MODULES` (`crates/insular/src/runtime/island_assets/runtime.rs`) copies every module whenever any island exists, so a page with one tiny island still loads/installs the whole graph. Motion-only vdom/diffpatch code (motion config/initial style, exit hook) also lives in the shared runtime.
- `js/runtime/scripts/check-size.sh` measures raw + gzip totals; `js/salt/scripts/check-size.sh` and motion bundle budgets are separate. The repo gate runs both npm checks.

Scope/options to weigh in a short design note (research/, then PLAN §11):
- Minify the generated `dist` modules at build time in Rust (oxc minifier or an equivalent already-allowed toolchain; record any new dependency in PLAN §11 and §14, keep the no-Node build path, deterministic byte-identical output, source maps optional/off).
- Tree-shake per page/island usage: emit/serve only the runtime modules a page's islands actually import (like salt/motion feature bundles), slim the `runtime.js` barrel, or split shared modules; keep static build, ViewEngine/host-rendered pages and import-map resolution working.
- Move motion-only code out of the core `vdom`/`diffpatch` path into the motion bundle where the browser can load it only on motion pages; share/dedupe helpers across modules (class normalization, expr helpers, effect/focus helpers) and remove dead branches/debug strings that add raw bytes.
- Check whether compile-time codegen (generated views/static markup) can replace runtime interpretation on hot paths without breaking focus/hydration/component VNode semantics.

Targets:
- Reduce the shipped runtime footprint materially (proposal: at most ~45 KiB raw / ~14 KiB gzip for the full runtime, and/or a per-page footprint cap that counts only modules that page loads; motion bundle kept within its own budget), measured by `check-size.sh` and a new per-usage report. Lower the budgets in `check-size.sh`/PLAN §11 to the new measured values instead of raising them.
- Keep all 618+ runtime tests, Rust tests, site/e2e tests and 100% line/function coverage green; no behavior, hydration, focus, determinism or public API regressions; docs updated with the new sizes and how tree-shaking works.
- Do not simply delete JSDoc/source comments by hand from `dist`; generate the optimized output from `src` through the build path.

Done when: the runtime (and per-page module footprint) is materially smaller with measured before/after numbers in the card evidence and PLAN §11, budgets are lowered to match, and `./scripts/check.sh` is green.

## Done evidence

Runtime 74,576->32,013 B raw, 22,196->13,146 B gzip on this card alone, then 74,576->36,890 B raw, 22,196->14,711 B gzip at merged HEAD with the range-island and live-form fixes (budgets 32 KiB/13 KiB raised to 37 KiB/15 KiB); motion 20,958->11,686 B raw, 6,811->5,040 B gzip (budgets 12 KiB/5 KiB); per-usage HTML island 7 modules 22,552/9,244 B on this card alone, then 26,584/10,519 B at merged HEAD, TSX 10 modules 30,742/12,553 B then 35,619/14,118 B; salt 17,822/9,746 B (18 KiB/10 KiB). Build-time oxc minify, direct-module import rewrite with full-barrel fallback, motion exit hook moved to presence, usage-report caps, docs/PLAN/research updated; 619 runtime + Rust tests and full scripts/check.sh pass (100% lines/functions).
