# Declarative motion components (insular-0169)

Date: 2026-12-31
Status: design record + implemented Phase 1/2 (tween, spring, gestures, enter/exit); drag, scroll-linked and layout/FLIP documented as deferred slices
Drivers: card `insular-0169`; primary reference Motion (motion.dev); connects to `insular-0161` FLIP notes and `research/tsx-declarative-bindings.md` Layers 2/3

## Question

How should Insular ship first-class declarative animations usable from both
`.html` templates and `.tsx` components without npm packages, while preserving
deterministic server rendering, progressive enhancement, reduced-motion
support, island transition integration, and a small tree-shaken client runtime?

## Options weighed

| Decision | Options | Chosen | Why |
|---|---|---|---|
| Component surface | dedicated `motion-div`/`motion-img` tags vs generic `<motion as="tag">` vs both | one generic `<motion as="tag">` (default `div`) and TSX `<Motion as="tag">` | One component means one prop table, one type declaration and one lowering path in HTML, TSX, JS view codegen and `components!` builders; `as` accepts safe lowercase standard/custom tags and falls back to `div` for invalid or document-level/script tags. Dedicated tag aliases can be added later without changing props. |
| Built-in import namespace | implicit global `motion` tag vs files generated for each site vs explicit built-in import | explicit HTML `href="insular:motion"`; TSX `import { Motion } from "@insular/runtime"` | Preserves the explicit-import invariant (`PLAN.md` §2.4). HTML imports the built-in namespace directly; TSX lowering maps `Motion` to the same template import and client `h(Motion, …)` path; authoring types come from generated `.insular/runtime.d.ts`. |
| Builtin implementation | files in a temp dir (email pattern) vs AST special-case in `insular-core` | `BuiltinComponent::Motion` on `ComponentDef` in `insular-core`, rendering through shared `template::motion::render_element` | Builtin needs structured map/list prop values, variant resolution and deterministic style generation that a text template could not express; sharing `render_element` keeps the interpreter and proc-macro builders byte-identical. |
| Runtime engine scope | full JS timeline engine vs CSS/WAAPI first with minimal JS fallback + JS spring solver | WAAPI (`element.animate`) for tween when present, small JS interpolation fallback, small physics integrator for springs, direct inline `opacity`/`transform` style updates | Tween on the compositor in real browsers without shipping a framework; styles limited to `opacity` and transform fields (`x`, `y`, `scale`, `scaleX`, `scaleY`, `rotate`); no arbitrary CSS animation engine. |
| SSR initial state | omit styles (flash/enter from final) vs inline initial values + no-JS/reduced safety CSS | inline deterministic style from resolved `initial` plus page-level `<style>` reduced-motion rule and `<noscript><style>` override | No flash and no layout shift: SSR and client VNode build the same `data-insular-motion` JSON and style. No-JS and reduced-motion visitors still see readable content at final visibility instead of hidden initial state. |
| Exit/unmount integration | transition-owned timers/classes vs patcher-cooperative presence hook | `data-insular-motion-exiting` marker + `globalThis.__insularMotionExit` hook installed by the optional `presence` module; `diffpatch` defers removal, skips exiting nodes in subsequent patches | Exit belongs to the DOM lifecycle, not to reducer phases; the core patcher only pays a tiny attribute/hook check and pages without `exit` include no presence code. Reduced motion returns false so removal is immediate. |
| Salt/bridge/`insular:render` swaps | separate mount per integration vs same event pattern as salt | motion bundle listens to `insular:render` and mounts new `[data-insular-motion]` elements; already-mounted elements are skipped via WeakSet | Matches existing salt/swapped-island lifecycle; no coupling to the island runtime. |
| Tree-shaking | always ship full motion runtime in island bundle vs per-page feature bundle like salt | standalone per-page `motion-<hash>.js` generated from rendered `data-insular-motion` configs; features `tween` (base), `spring`, `gesture`, `presence`; empty usage emits nothing | Same machinery and cache-sharing as salt; pages without motion emit no motion script/style file. TSX/HTML manifests report `usage.motion`. |
| TSX/HTML parity | two client/server implementations vs shared canonical attrs | `vdom.motionVNode` builds canonical config JSON, initial style and forwarded attrs matching `template::motion::render_element`; JS view codegen emits raw motion props (not `attrValue`) | Hydration comparison is exact; parity tests cover server template, client VNode attrs, JS view codegen, macro builders and the gallery fixture. |

## Decisions settled

- **Surface:** `<motion as="…">` in HTML with `<link rel="insular-import" href="insular:motion">`; `<Motion as="…">` in TSX with `import { Motion } from "@insular/runtime"`.
- **Props:** `as`, `initial`, `animate`, `exit`, `variants`, `transition`
  (`type`, `duration`, `easing`, `delay`, `stagger`, spring `stiffness`,
  `damping`, `mass`), `whileHover`, `whileTap`, `whileFocus`. HTML accepts
  kebab-case aliases (`while-hover`); TSX keeps camelCase; both normalize to the
  same config key. Times are seconds. Default tween is 0.3s `ease-out`; default
  spring is stiffness 100, damping 10, mass 1. Transform/opacity values only.
- **SSR:** element carries `data-insular-motion` canonical sorted JSON and an
  inline style in fixed property order (`opacity`, then transform in
  x/y/scale/scaleX/scaleY/rotate order). `style` strings from callers merge
  after motion initial style; forwarded `class`/`id`/`data-*`/`aria-*` apply to
  the target root. `:island` and named slots on motion are rejected; deferred
  props report a located diagnostic.
- **Runtime:** standalone tree-shaken bundle, core style/state/driver modules
  plus optional feature modules. Mount applies enter animation, reduced motion
  jumps to final state (and skips gestures/exit), gestures compose over base
  target, exit hook defers removal until the exit animation completes.
- **Integration:** island `diffpatch` ignores exiting nodes; TSX and HTML
  islands render motion elements via `Motion` / `motionVNode`; `insular test`
  snapshots include deterministic motion HTML/JS and TSX manifest includes
  `usage.motion`; gallery previews inline the same bundle; `RenderMetadata`
  exposes motion usage and `ViewEngine::motion_bundle`.
- **Budgets:** runtime unchanged at 60 KiB raw / 20 KiB gzip (61,170 B raw /
  18,972 B gzip observed); motion modules budget 24 KiB raw / 8 KiB gzip
  (20,958 B raw / 6,811 B gzip observed). Tree-shaken bundles observed:
  tween-only 15,822 B raw / 4,200 B gzip; tween+spring 18,451 B raw / 4,662 B
  gzip; all features 20,055 B raw / 4,986 B gzip. No new dependencies.
- **Inline style note:** motion SSR and the runtime write deterministic
  `opacity`/`transform` inline styles on motion elements (the card's SSR
  initial-style requirement). The e2e HTML validator disables
  `no-inline-style` with a written reason; authored component `style` objects
  remain rejected and ordinary markup still follows the token/class rule.

## Verified measurements (commands run in this worktree)

- `cargo test -p insular-core motion`: 17 passed (then 18 after added edge
  coverage).
- `cargo test -p insular motion_assets`: 8 passed.
- `cargo test -p insular motion`: TSX/motion lowering, authoring types, macro
  parity and site build/manifest tests passed; gallery parity `motion_card`
  passed.
- `cd crates/insular/js/runtime && npm run check`: typecheck, lint, format,
  vitest (581 tests across 13 files, including 28 motion tests), and size check
  passed; sizes above.
- Generated bundles measured from a temporary 3-page site: tween-only
  `15822` B raw / `4200` B gzip, spring `18451` B raw / `4662` B gzip, full
  `20055` B raw / `4986` B gzip; pages with identical features share one
  `motion-<hash>.js`; pages without motion get no motion script/style.
- `npx playwright test tests/motion.spec.ts`: 6 passed (Chromium + WebKit:
  enter/gestures, reduced motion, no motion script on non-motion page);
  `npx playwright test tests/a11y.spec.ts -g motion-card`: valid HTML + axe
  pass.
- `./scripts/check.sh`: all steps passed, including `cargo llvm-cov
  --workspace --all-targets --fail-under-lines 100 --fail-under-functions 100`
  (100% lines and functions, 0 missed), runtime/salt/motion size checks, e2e
  suite (115 passed, 31 intentionally skipped), example CSS/site checks, and
  fresh-site scaffold check.

## Deferred slices (tracked in `PLAN.md` §18)

- Drag and momentum (`drag`, `whileDrag`): pointer capture/move, velocity and
  inertial release integrated with gesture targets.
- Scroll-linked progress (`scroll`): ScrollTimeline when available with scroll
  listener fallback and deterministic tests.
- Layout/shared-layout FLIP (`layout`): measure keyed reorder in the patcher
  before/after patch and animate via the transform driver.

These props currently fail analysis with a located "deferred motion slice"
diagnostic instead of being silently ignored. Their scanner/serializer/config
seams are in place so adding them is an optional bundle module, not a surface
change.

## Review follow-ups (insular-0183)

Follow-ups from the GLM review of insular-0169:

- **Forwarded attributes:** SSR `template::motion::render_element` filters
  `forwarded` through `template::motion::is_forwarded_attr`, the same
  `class`/`id`/`style`/`data-*`/`aria-*` whitelist used by client
  `vdom.motionVNode` (where `key` is VNode metadata, not a DOM attribute).
  Builtin motion analysis rejects any other attribute (including `href`/`title`)
  with a located diagnostic at the attribute name instead of letting SSR and
  hydration disagree; the analysis diagnostic propagates through TSX
  compilation.
- **Slot diagnostics:** `validate_slots` receives the component invocation
  element span, so unmatched default/named slot errors and builtin named-slot
  errors carry `file:line:col` locations.
- **TSX motion analysis errors:** `site/tsx/pipeline::compile_components`
  analyzes lowered templates with aliases of all lowered component templates
  and propagates `TemplateError` diagnostics as `TsxError::Template` instead of
  falling back to an empty `MotionUsage`.
- **Alias validation:** builtin motion import registration validates `as` with
  `validate_tag_name` like file imports (shared `report_invalid_import_name`),
  so invalid aliases never register unreachable tags.
- **Budgets:** the `docs/components.md` budget paragraph was checked against
  `js/runtime/scripts/check-size.sh` and `PLAN.md` §11 row 195; runtime 37 KiB /
  15 KiB, per-usage 26/11 and 35/14 KiB, and motion 12 KiB / 5 KiB budgets with
  observed 36,890 B / 14,711 B, 26,584/10,519, 35,619/14,118, 11,686/5,040 and
  tween-only 9,178/3,774 match the current build.

## Style delivery modes (insular-0198, 2027-01-01)

Follow-up card `insular-0198` replaced inline motion styles as the default with
a generated per-page stylesheet while keeping inline as an explicit opt-in.

- **Config:** `insular.json` `motion.styles` is a typed enum (`"stylesheet"`
  default, `"inline"` opt-in) parsed by the validated config parser; invalid
  values report a located diagnostic naming `motion.styles`.
- **Shared declarations:** Rust `template::motion::motion_declarations` and the
  client `vdom.motionVNode` build the same deterministic declaration block
  (initial `opacity`/`transform`, then path custom properties/`offset-path`/
  `offset-distance`). The stylesheet id is the lowercase 16-hex-digit FNV-1a 64
  hash of that block in both Rust and TypeScript (`motion_style_id` /
  `motionStyleId`), so hydration attributes match.
- **Stylesheet mode:** no motion `style=`; `data-insular-motion-style="<id>"`
  and caller `style` untouched. The static build scans rendered pages, sorts and
  dedupes rules by id, and emits `[data-insular-motion-style="<id>"]{...}` in a
  content-hashed `motion-<hash>.css` linked at the start of `<head>` before
  author stylesheets, so author CSS can override initial values by source
  order. Pages with no motion declarations emit no CSS asset. `ViewEngine`
  page/content/file rendering emits a per-response
  `<style data-insular-motion-rules>` block, and the gallery injects the same
  rule block. CSS asset budget: 2 KiB raw (`MOTION_CSS_ASSET_BUDGET`); measured
  288 B for a representative three-rule page and 84 B for one motion-card rule.
- **Inline mode:** keeps merged inline `style` as the documented CSS-05
  exception, emits no motion CSS asset or style id, and generated HTML views /
  TSX client modules and islands select inline client output (`"inline"`
  argument or `setMotionStyleMode("inline")`).
- **Runtime:** animation logic is unchanged; mount applies the initial
  declarations inline from config, including path custom properties, so
  fragments swapped via bridge/SSR hosts without a matching stylesheet rule
  start correctly. Inline runtime values override generated rules while
  animating.
- **Measured sizes:** runtime 39,735 B raw / 15,981 B gzip (budget 40 KiB /
  16 KiB), HTML island 29,231 B / 11,711 B (budget 30 KiB / 12 KiB), TSX island
  38,466 B / 15,392 B (budget 39 KiB / 16 KiB), motion worst case 16,112 B /
  6,646 B (budget 16 KiB / 7 KiB), tween-only 9,245 B / 3,764 B, tween+path
  13,578 B / 5,390 B. No new dependencies.
