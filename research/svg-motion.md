# Declarative SVG motion and path animations (insular-0186)

Date: 2027-01-01
Status: research record + implemented MVP (SVG motion targets, SVG attribute
forwarding, normalized stroke draw and motion along a path); path morphing is
documented as a deferred slice
Drivers: card `insular-0186`; builds on `insular-0169` / `research/motion-components.md`
and the existing `<motion>` / `<Motion>` surface

## Question

Can the existing declarative motion component grow an SVG-capable surface and
path animation presets (stroke draw-on/draw-off, path morphing, motion along a
path) while preserving deterministic SSR/hydration parity, reduced-motion and
no-JavaScript safety, accessibility, the tree-shaken per-page motion bundle and
the existing runtime budgets without adding dependencies?

## Options weighed

| Decision | Options | Chosen | Why |
|---|---|---|---|
| Surface | separate `<motion-svg>` component vs extend generic `<motion as>` | extend `<motion as>` / `<Motion>` with lowercase SVG targets (`svg`, `g`, `path`, `circle`, `ellipse`, `line`, `polyline`, `polygon`, `rect`, `text`, `use`, `defs`, …) | One component keeps one prop table, one HTML/TSX lowering path, one config JSON and one runtime mount path; `as` already accepted lowercase tags, and SVG targets fit `initial`/`animate`/gestures/variants/exit without a second implementation. |
| SVG attributes | reject everything except the forwarding whitelist vs forward a fixed SVG allowlist whenever the target is SVG | fixed allowlist (`d`, geometry, `viewBox`, `preserveAspectRatio`, `xmlns`, presentation `fill`/`stroke`/…, `role`/`focusable`/`tabindex`) only when `as` statically names an SVG target; other combinations report a located diagnostic | SVG elements are useless without geometry/presentation attributes, but forwarding arbitrary attributes would weaken the explicit forwarding contract. Analysis knows the static target and diagnoses mismatches instead of letting SSR and hydration disagree. |
| CamelCase SVG targets | accept `as="clipPath"`/`linearGradient` vs keep lowercase-only targets | lowercase-only targets; camelCase SVG elements stay literal children of an `as="svg"` motion element | `as` has always normalized to lowercase for safe tag validation; keeping it lowercase avoids changing tag semantics and still lets `.svg` components and literal children preserve casing. |
| Stroke draw | measure paths with `getTotalLength()` in JS vs normalize with SVG `pathLength="1"` + `stroke-dasharray:1` + `stroke-dashoffset` | `pathDraw: { from?, to? }` (progress 0..1, defaults 0→1) emitting `pathLength="1"`, `stroke-dasharray="1"` and deterministic `stroke-dashoffset`; `{ from: 1, to: 0 }` draws off | `pathLength` lets the browser normalize any supported shape without DOM measurement or path geometry parsing, so SSR can emit exact initial attributes/styles and the client only interpolates one number. Drawable targets are limited to SVG shapes supporting `pathLength`; other targets report a diagnostic. |
| Motion along a path | SVG SMIL `<animateMotion>` vs JS `getPointAtLength` measurement vs CSS motion path (`offset-path` + `offset-distance`) | `pathFollow: { path, from?, to? }` emitting `offset-path:path('…')` and deterministic `offset-distance`, animated by the path feature module | CSS motion paths need no path geometry parser or DOM measurement, SSR emits the same inline style, and Chromium and WebKit (Playwright) both compute `offset-path` on SVG and HTML elements. SMIL has weaker reduced-motion/script control and `getPointAtLength` would require client measurement that SSR cannot mirror deterministically. |
| Path data validation | full SVG path grammar parser vs allowlist syntax guard + diagnostics | allowlist guard: trimmed data must start with `M`/`m`, contain a digit and use only SVG command letters, numbers, exponents, separators and ASCII whitespace; static `pathFollow` objects are validated in analysis, invalid runtime values are ignored | Prevents style/attribute injection in `offset-path:path('…')` and catches obvious mistakes deterministically without a geometry parser; it is not a full grammar validator (browser `path()` remains the final syntax check). |
| Path morphing | full normalizer/interpolator vs limited same-command interpolation vs defer | defer; `pathMorph` reports a located "deferred motion slice" diagnostic | Morphing needs command normalization (relative/absolute, implicit commands, arcs, flags, compatible command counts) and a deterministic interpolation contract; that is a separate card and is tracked in `PLAN.md` §18. |
| Runtime integration | always include path code in the base motion bundle vs optional feature module | new tree-shaken `MotionFeature::Path` (`path.js`) included only for `pathDraw`/`pathFollow`, hooked from `core.ts` through `typeof` guards like `spring`/`gesture`/`presence` | Pages without path presets keep the tween-only bundle free of path code; the path module reuses transition parsing/easing/stagger and the spring solver when present, keeps its own WeakMap cancellation and coexists with base tween/gesture animations. |
| Safety and parity | rely on JS to reveal content vs CSS custom properties in the existing safety style block | SSR/vdom emit `--insular-motion-dash-to` / `--insular-motion-path-to` custom properties; the reduced-motion and `<noscript>` styles override `stroke-dashoffset` / `offset-distance` to those final values | No-JS and reduced-motion visitors see the final drawn/positioned state without a flash; the runtime marks `data-insular-motion-ready` when enter and path work complete and jumps to final state under reduced motion. |

## Implemented MVP surface

- **SVG targets and attributes:** `is_svg_motion_tag` / `is_svg_motion_attr`
  mirror the client `motionVNode` lists. Static SVG attributes on a non-SVG
  target or without a static SVG `as` target produce a located diagnostic.
  CamelCase SVG children inside `as="svg"` keep their case in templates; the
  client patcher creates SVG-namespace elements with `createElementNS` so
  client-only motion and child nodes render as real SVG.
- **`pathDraw` (HTML `path-draw`, TSX `pathDraw`):** values map or variant name
  with `from`/`to` numbers in `[0, 1]` (defaults `0` and `1`). Requires a
  static SVG shape target (`path`, `circle`, `ellipse`, `line`, `polyline`,
  `polygon`, `rect`). SSR/vdom emit `data-insular-motion-draw`, `pathLength="1"`,
  `stroke-dasharray="1"`, initial `stroke-dashoffset` (`1 - from`) and the
  `--insular-motion-dash-to` custom property (`1 - to`). Runtime animates
  `stroke-dashoffset` with the tween or spring transition, honoring delay,
  stagger and easing; reduced motion jumps to the final offset.
- **`pathFollow` (HTML `path-follow`, TSX `pathFollow`):** values map or variant
  name with `path` SVG path data and optional `from`/`to` in `[0, 1]`. SSR/vdom
  emit `data-insular-motion-follow` and inline
  `offset-path:path('…');offset-distance:<from*100>%;--insular-motion-path-to:<to*100>%`.
  Runtime animates `offset-distance` on the same tween/spring drivers; reduced
  motion and the no-JS style block place the element at the final distance.
  Any motion target (HTML or SVG) may use `pathFollow`.
- **Deferred:** `pathMorph` reports the existing deferred-slice diagnostic and
  is tracked in `PLAN.md` §18. `drag`/`whileDrag`, `scroll` and `layout`
  remain deferred as before.
- **Accessibility:** SVG motion keeps `role`, `focusable`, `tabindex`,
  `aria-*` and `data-*` forwarding; announced SVGs use `role="img"` plus
  `aria-label`/`<title>`, decorative ones use `aria-hidden="true"`. Motion is
  still non-essential enhancement and honors reduced motion.
- **No new dependencies:** validation, interpolation and runtime hooks live in
  the existing Rust and TypeScript modules.

## Browser and path constraints recorded

- **Browser support:** CSS `offset-path: path(…)` / `offset-distance` and
  `pathLength` stroke normalization were verified in Chromium and WebKit via
  Playwright. Older browsers without `offset-path` still render the SVG at its
  initial position/attributes; no JS fallback tries to emulate geometry.
- **Shape support:** `pathDraw` is limited to SVG geometry elements that
  support `pathLength`; `stroke-dasharray`/`stroke-dashoffset` are emitted as
  SVG attributes and can be overridden by author CSS. `pathDraw` owns those
  attributes plus `pathLength` on the element (preset attributes are applied
  after forwarded attributes so the preset wins deterministically).
- **Path parsing/measurement:** the MVP never measures paths or parses path
  geometry. `pathFollow` passes validated path data to the browser's
  `offset-path`; invalid or hostile path strings are rejected by the shared
  syntax guard (no quotes, parentheses, semicolons or backslashes).
- **Morphing limits (deferred):** compatible `d` strings require matching
  normalized command sequences; arcs (`A`/`a`) carry flag/rotation semantics
  that cannot be linearly interpolated without splitting; relative/absolute
  and shorthand commands (`H`/`V`/`S`/`T`) must be normalized first. This is why
  morphing is a separate slice rather than a string interpolation shortcut.

## Verified measurements (commands run in this worktree)

- `cargo test -p insular-core motion`: 31 passed (analyzer, SSR, SVG helpers,
  path preset validation and rendering).
- `cargo test -p insular motion_assets`: 8 passed (Path feature collection,
  bundle inclusion, safety styles); `cargo test -p insular svg_path_motion`:
  2 passed (site build HTML + TSX island manifest `"motion":["path","tween"]`).
- `cargo test -p insular motion` (TSX/motion): 29 passed including SVG path
  lowering, SSR parity, authoring types and located diagnostics; gallery parity
  `svg_motion_card` passed.
- `cd crates/insular/js/runtime && npm run check`: typecheck, lint, format,
  vitest (689 tests across 16 files, including 38 motion tests) and size checks
  passed.
- `npx playwright test tests/motion.spec.ts`: 12 passed (Chromium + WebKit:
  enter/gestures, SVG stroke draw + path follow, reduced motion, no-JavaScript
  safety style, non-motion page); `a11y.spec.ts -g svg-motion-card`: valid HTML
  and axe pass in Chromium.
- Sizes after this card, re-measured on merged main with the oxc 0.164 build: runtime `39,382` B raw / `15,777` B gzip (budget
  40 KiB / 16 KiB); HTML island `28,878` B / `11,507` B (budget 30 KiB /
  12 KiB); TSX island `38,113` B / `15,188` B (budget 39 KiB / 16 KiB); motion
  worst case `15,633` B raw / `6,555` B gzip (budget 16 KiB / 7 KiB);
  tween-only `9,245` B / `3,764` B; tween+path `13,099` B / `5,299` B. The
  growth is the SVG attribute/path preset parity code in `vdom`/`diffpatch`
  plus the optional `path.js` module; budgets were raised in `PLAN.md` §11 row
  218 with these measurements.

## Deferred slices

- **Path morphing (`pathMorph`):** normalized SVG path parser/interpolator
  shared by Rust SSR validation and the client runtime, compatible-command
  diagnostics, arc handling or explicit rejection, and `path` feature module
  tests/e2e; currently reports the deferred-slice diagnostic.
- **CamelCase motion target tags:** `as="clipPath"`/`linearGradient` etc. stay
  literal SVG children inside `as="svg"`; accepting them as targets needs a
  casing-preserving target model.
- **Offset rotation and arc-length options:** `pathFollow` always uses the
  browser's default `offset-rotate: auto`; explicit `rotate`/`startOffset`
  options can be added to the same preset map.
- Existing deferred motion slices (`drag`/`whileDrag`, `scroll`, `layout`/FLIP)
  remain in `PLAN.md` §18.


## Style delivery modes (insular-0198, 2027-01-01)

The SVG path preset declarations (`--insular-motion-dash-to`, `offset-path`,
`offset-distance`, `--insular-motion-path-to`) are part of the same shared
declaration list as initial `opacity`/`transform`. With the new default
`motion.styles: "stylesheet"`, SVG motion elements carry
`data-insular-motion-style` ids instead of inline `style`; the per-page
`motion-<hash>.css` rules set the same declarations (for example
`[data-insular-motion-style="a2519a46dcb71220"]{opacity:0;--insular-motion-dash-to:0.25}`)
and the safety `<style>`/`<noscript>` rules still override them with
`!important` for reduced motion/no-JS. Inline mode remains available as the
explicit opt-in and keeps the previous `style=` output. The runtime path module
also writes the path custom properties inline on mount, so swapped SVG path
fragments without a matching generated rule start at their initial draw/follow
state. Client `motionVNode` computes the same FNV-1a 64 id from the same
declaration block. Representative three-rule CSS asset measured 288 B against
the 2 KiB `MOTION_CSS_ASSET_BUDGET`; runtime/motion budgets stayed at
40 KiB/16 KiB and 16 KiB/7 KiB with observed 39,735 B/15,981 B gzip and
16,112 B/6,646 B gzip.
