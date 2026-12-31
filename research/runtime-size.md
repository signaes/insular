# Shipped island runtime size

Date: 2026-12-31
Status: decision record; implemented in card `insular-0177`
Related: PLAN §11 decision 195, dependency allowlist in `plan/architecture.md`, PLAN §18 deferred ideas

## Question

The 12 runtime modules copied to `out/islands/` measured 74,576 B raw /
22,196 B gzip (budget 73 KiB raw / 22 KiB gzip), and the motion feature modules
measured 20,958 B raw / 6,811 B gzip (budget 24 KiB / 8 KiB). The dist files
were unminified `oxc_codegen` output with JSDoc and formatting intact, the
`runtime.js` barrel statically re-exported every module, and a page with one
small island loaded the entire graph. How much can shipped bytes drop without
changing behavior, hydration, focus, determinism, the page/asset contract, or
the public runtime API?

## Before/after measurements

All numbers are from `crates/insular/js/runtime/scripts/check-size.sh` and
`scripts/usage-report.mjs`; gzip totals use the same `gzip -c` commands as
`check-size.sh`.

| Measurement | Before | After | Budget |
|---|---:|---:|---:|
| Runtime modules raw (12) | 74,576 B | 36,890 B | 37 KiB = 37,888 B |
| Runtime modules gzip (12) | 22,196 B | 14,711 B | 15 KiB = 15,360 B |
| Motion modules raw (7) | 20,958 B | 11,686 B | 12 KiB = 12,288 B |
| Motion modules gzip (7) | 6,811 B | 5,040 B | 5 KiB = 5,120 B |
| HTML island page closure (7 modules) | full graph 74,576 B / 22,196 B | 26,584 B / 10,519 B | 26 KiB / 11 KiB |
| TSX island closure (10 modules) | full graph 74,576 B / 22,196 B | 35,619 B / 14,118 B | 35 KiB / 14 KiB |
| Salt worst case raw / gzip | 34 KiB / 16 KiB budget | 17,822 B / 9,746 B | 18 KiB / 10 KiB |

Per-module after (raw / gzip): `runtime.js` 276/125, `vdom.js` 4,174/1,695,
`expr.js` 1,589/553, `diffpatch.js` 6,729/2,496, `island.js` 10,075/3,645,
`events.js` 887/430, `focus.js` 1,782/885, `drag.js` 995/468, `component.js`
7,138/2,794, `bridge.js` 1,927/1,007, `effects.js` 1,010/375, `channel.js`
308/238 (after merging the range-island and live-form runtime fixes).

Motion feature profiles after (raw / gzip): tween only 9,178/3,774,
tween+spring 10,485/4,413, tween+gesture 9,639/3,985,
tween+presence 9,918/4,190, all features 11,686/5,040.

## Options weighed

1. **Minify generated dist at Rust build time.** Rejected a Node build path
   (Invariant: the crate builds without Node). `oxc_codegen`'s `minify` alone
   removed comments/whitespace and took the runtime to 49,418 B raw /
   16,164 B gzip, still above the ~45 KiB / ~14 KiB target. Adding
   `oxc_minifier` 0.96.0 (same pinned oxc release line as the existing
   `oxc_*` crates) with `compress` + mangling and passing the returned scoping
   to codegen took it to 34,892 B / 13,752 B gzip before code changes, and to
   the final 36,890 B / 14,711 B after the motion-hook and dedupe changes.
   - Top-level mangling is enabled only for standalone runtime ESM modules.
     Salt and motion modules are concatenated into a single bundle by
     `strip_module_borders`; their exported and cross-module top-level names
     must stay stable, so their top-level mangling stays off (function-local
     mangling is still on). Keeping this rule per target mode avoids broken
     cross-module references in feature bundles.
   - `strip_module_borders` was line-based from the unminified era and failed
     on single-line minified `import{...}from"...";export function...` output.
     It now scans top-level statements while skipping strings, template
     literals, comments and nested blocks, with table-driven tests.
   - The new dependency is recorded in PLAN §11 (decision 195) and the dependency allowlist in `plan/architecture.md`.

2. **Per-page tree-shaking of runtime modules.** Instead of generating
   per-page `runtime-<hash>.js` files and changing the import map URL contract
   (which would touch host-rendered pages, gallery, and every existing asset
   assertion), the build keeps `/islands/runtime.js` as the full-barrel
   fallback and rewrites named runtime imports in generated island modules
   (`islands/<name>.view.js`, `islands/<name>.js`, `tsx/**/*.js` adapters and
   HTML child modules) to direct module files (`./vdom.js`, `./expr.js`,
   `./component.js`, …). The injected bootstrap imports `mountAll` from
   `<base_path>island.js` directly. The symbol-to-module map is derived from
   the embedded dist exports, so it cannot drift; imports that are not
   resolvable (unknown symbol, namespace/default import, side-effect import,
   unparseable source) keep the original runtime import as a safe full-barrel
   fallback. All module files are still copied to `out/islands/`, and the
   import map still maps `@insular/runtime` to `/islands/runtime.js` for
   handwritten modules, ViewEngine/host-rendered pages, and gallery previews.
   A small HTML island now fetches 7 modules (26,584 B raw / 10,519 B gzip); a
   TSX island with lifecycle/events/effects fetches 10 (35,619 B / 14,118 B);
   the worst case remains the full 12-module barrel.

3. **Move motion-only code out of the shared runtime.** The exit marker logic
   (`data-insular-motion`, `data-insular-motion-exiting`) moved from
   `diffpatch.ts` to the optional motion `presence.ts` bundle: `diffpatch`
   now calls the generic `__insularMotionExit` hook, catches failures, and
   tracks deferred nodes in a module-local `WeakSet`; `installMotionExitHook`
   marks `data-insular-motion-exiting` only when the exit animation starts.
   `motionVNode`/`Motion` serialization stays in `vdom.ts` by design:
   generated HTML views call `motionVNode(...)` synchronously while building
   a VNode, TSX client code calls `h(Motion, ...)` on the same path, and
   `h(Motion)` must keep working for direct API users even when the standalone
   motion bundle is not loaded. The motion bundle is a non-importable
   concatenated script (`export`/`import` syntax stripped), so it cannot
   provide a synchronous named export to the core runtime; moving it would
   either regress the public `h(Motion)`/`motionVNode` path or require global
   load-order coupling. The motion runtime drivers (`style`, `state`, `driver`,
   `spring`, `gesture`, `presence`) already live only in the motion bundle.

4. **Dedupe/dead code.** Removed the duplicated synthetic dispatch-event shape
   in `component.ts`, the duplicate `params.toString()` call in `bridge.ts`,
   and the motion attribute/hook checks in `diffpatch.ts`. Kept diagnostic
   strings that tests assert on; message text is behavior, not dead debug
   noise.

## Follow-up hardening (insular-0179)

- `js_bundle::strip_module_borders` now runs a lexical scanner that skips
  regular-expression literals (character classes and escapes included) and
  distinguishes regex from division from token context, so a regex containing
  `;`, braces or `import`/`export` text cannot desynchronize concatenation.
  `skip_literal` advances escaped characters by UTF-8 width, and identifier and
  punctuation tokens advance by scalar width so non-ASCII sources stay
  boundary-safe. Current salt and motion bundle outputs stayed byte-identical
  before and after the change.
- `scripts/usage-report.mjs` counts the `html-island` closure from `island.js`
  plus the direct runtime imports of a generated HTML island view, read from
  `tests/fixtures/html-island.view.js`; a Rust test keeps the fixture equal to
  `generate_view` plus runtime-import rewriting and the report rejects unknown
  modules in a closure. Measured footprints above are unchanged: HTML island 7
  modules 26,584 B / 10,519 B gzip, TSX island 10 modules 35,619 B / 14,118 B
  gzip, full runtime 36,890 B / 14,711 B gzip.
- Handwritten island `.js`/`.ts`/`.tsx` modules are explicitly UTF-8 text:
  invalid UTF-8 fails with a located diagnostic instead of a byte copy, while
  component CSS and runtime module assets remain raw byte copies.

## Determinism and verification

- Minified dist is generated from `src/` by `crates/insular/build.rs`; `dist/`
  is checked in as generated output and never hand-edited.
- Build-time minification/output is deterministic: rebuilding after touching
  all runtime/salt sources produced byte-identical `dist` hashes
  (`DETERMINISTIC_OK`).
- The existing 619 runtime Vitest tests, Rust unit/integration tests, and the
  Playwright browser checks (gallery islands, motion, salt, scope, e2e) were
  run via the repository gate.
- Budgets in `js/runtime/scripts/check-size.sh`, `js/salt/scripts/check-size.sh`,
  and `scripts/usage-report.mjs` were lowered to the measured values rather
  than raised.