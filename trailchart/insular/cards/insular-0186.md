+++
id = "insular-0186"
title = "Spike/implement a declarative motion component for SVG including path animations"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-31T22:14:02Z"
+++

Spike / implement a declarative motion component for SVG that lets users author complex SVG animations declaratively, including Path animations.

Investigate and, if feasible, implement an SVG-capable motion surface that fits Insular's existing declarative motion component and runtime:
- API shape for HTML and TSX parity: SVG elements (svg, g, path, circle, polygon, etc.) and props/presets for animated SVG attributes and transforms; integration with the existing Motion/MotionProps surface or a separate built-in SVG motion component.
- Path animations: stroke draw-on/draw-off (pathLength/stroke-dasharray/stroke-dashoffset or equivalent), path morphing between compatible d strings, and/or motion along a path (offset-path / animateMotion style), with deterministic validation and diagnostics for unsupported shapes.
- SSR/hydration parity: deterministic serialized config and initial SVG attributes/styles in server output; matching client vdom/motionVNode behavior; clean behavior for islands, swaps and exit animations.
- Timeline/variants/stagger/spring/tween support as befits complex SVG scenes without breaking the existing page-level motion bundle tree-shaking and size budgets.
- Reduced-motion/no-JS safety, accessibility (decorative vs announced SVG), no new dependencies without a card/decision, and no regressions in existing motion, hydration or determinism.

Deliverable: a short spike/research note (research/) comparing options and limits (especially path morphing, browser support, path parsing/measurement constraints), a PLAN decision row if durable, and if feasible an MVP of declarative SVG motion + path animation slices with HTML/TSX parity, Rust SSR tests, runtime/vitest tests, Playwright e2e coverage, docs updates and budget checks. Otherwise record the recommended subset and remaining deferred slices explicitly.

Done when: the spike decision is recorded, the feasible subset is implemented with deterministic SSR/client parity and tests, docs/PLAN are updated, and ./scripts/check.sh is green (or the card documents why it remains a researched deferral with concrete follow-up slices and no code regressions).

## Done evidence

Implemented SVG motion targets/attributes plus pathDraw/pathFollow presets with deterministic SSR/client parity, tests, docs, and green gate; path morphing deferred

### Implementation

- **Research/decision:** `research/svg-motion.md` compares separate vs extended motion surface, SVG attribute forwarding, `pathLength` draw normalization vs measurement, CSS `offset-path` vs SMIL/`getPointAtLength`, validation limits, morphing tradeoffs, runtime tree-shaking and safety/parity; `PLAN.md` §11 row 221 records the durable decision and budgets, §18 records deferred `pathMorph` (plus existing drag/scroll/layout slices). No new dependencies.
- **SSR/core:** `template/motion.rs` adds lowercase SVG target classification, a fixed SVG geometry/presentation/accessibility attribute allowlist forwarded only on SVG targets, path preset parsing/validation (`pathDraw`/`pathFollow` ranges and safe SVG path data), deterministic `motion_style` declarations (`--insular-motion-dash-to`, `offset-path:path('…')`, `offset-distance`, `--insular-motion-path-to`) and path attributes (`data-insular-motion-draw`, `pathLength="1"`, `stroke-dasharray="1"`, `stroke-dashoffset`, `data-insular-motion-follow`). `analyze/motion.rs` reports located diagnostics for SVG attributes without a static SVG target, `pathDraw` outside SVG shapes, invalid static ranges/path data, and deferred `pathMorph`.
- **Client parity/runtime:** `vdom.motionVNode` mirrors SVG targets/attributes, path config/style/attributes and canonical key aliases; `diffpatch.create` creates SVG elements in the SVG namespace (`createElementNS`); new optional `motion/path.ts` module animates draw/follow channels with tween/spring, delay/stagger/easing and cancellation, hooked from `core.ts` via `typeof` guards; `MotionFeature::Path` (`path`) tree-shakes `path.js` into per-page bundles; reduced-motion and `<noscript>` safety styles jump `stroke-dashoffset`/`offset-distance` to final custom-property values; TSX authoring types declare `MotionPathDraw`/`MotionPathFollow` and `pathDraw`/`pathFollow`/`pathMorph`.
- **Docs/gallery:** updated `crates/insular-cli/docs/components.md`, `islands.md`, `plan/syntax-reference.md`, `README.md`, and added gallery component `examples/gallery/components/svg-motion-card/` with a parity test.

### Tests and evidence

- `cargo test -p insular-core motion`: 31 passed (analyzer diagnostics, SVG helpers/path validation, SSR rendering/parity).
- `cargo test -p insular motion_assets`: 8 passed; `cargo test -p insular svg_path_motion`: 2 passed (HTML build bundle + TSX island manifest `"motion":["path","tween"]`); TSX motion tests 29 passed; gallery parity `svg_motion_card` passed.
- `cd crates/insular/js/runtime && npm run check`: typecheck, lint, format, 689 vitest tests (38 motion tests), size checks passed.
- Playwright: `tests/motion.spec.ts` 12 passed (Chromium + WebKit: existing motion, SVG stroke draw/path follow, reduced motion, no-JS safety, non-motion page); full gate e2e 128 passed / 32 intentionally skipped, including axe + HTML validation for the new gallery component.
- Sizes (re-measured on merged main with oxc 0.164): runtime `39,382` B raw / `15,777` B gzip (40 KiB / 16 KiB budget); HTML island `28,878` / `11,507` (30 KiB / 12 KiB); TSX island `38,113` / `15,188` (39 KiB / 16 KiB); motion worst case `15,633` / `6,555` (16 KiB / 7 KiB); tween-only `9,245` / `3,764`; tween+path `13,099` / `5,299`.
- `./scripts/check.sh` serialized under `/tmp/insular-gate.lock`: green, including 100% lines and functions coverage, clippy/doc/machete/audit, CSS/site checks, runtime/salt/e2e suites and fresh-site scaffold.

### Deferred

`pathMorph` remains a documented deferred slice with a located diagnostic (needs a normalized SVG path parser/interpolator and arc/command compatibility rules); camelCase motion target `as` tags, `pathFollow` rotation/offset options, and existing drag/scroll/layout slices remain deferred in `PLAN.md` §18.

GLM review: PASS (no blocking defects). Merge resolutions: PLAN §11 row renumbered 218 -> 221 (ureq/deps rows occupy 218-220) with card/research references updated; TS path validators aligned with Rust ASCII whitespace (no vertical tab) in vdom.ts and motion/path.ts plus a parity test case; dist/ regenerated with oxc 0.164; observed sizes re-measured and docs/card/research numbers updated. Merged at f2c0936; full ./scripts/check.sh green (128 e2e passed, coverage 100%); worktree removed.
