+++
id = "insular-0186"
title = "Spike/implement a declarative motion component for SVG including path animations"
state = "idle"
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
