+++
id = "insular-0198"
title = "Motion style delivery modes: generated per-page stylesheet (default) and inline"
state = "idle"
created = "2027-01-01T17:38:18Z"
+++

Add a site-level motion style delivery mode so the declarative motion surface can emit initial styles either inline (current behavior) or through a generated per-page stylesheet, with the generated per-page stylesheet as the default.

Motivation: CSS-05 forbids inline style= in generated markup; the current motion component (insular-0169) and the SVG path presets (insular-0186) emit initial declarations (initial opacity/transform, pathDraw/pathFollow custom properties, offset-path/offset-distance) as inline style. Inline also blocks author CSS overrides without !important. A generated per-page stylesheet keeps deterministic SSR, no-JS/reduced-motion safety, and lets author CSS override initial values.

Config:
- insular.json: "motion": { "styles": "stylesheet" | "inline" } parsed through the validated config parser as a typed enum (GEN-15); invalid value reports a located diagnostic naming the key.
- Default: "stylesheet". "inline" remains available as an explicit opt-in (documented CSS-05 exception for inline mode).
- Update existing sites/examples/gallery fixtures, snapshots and expected output for the new default; existing motion e2e/a11y/parity suites must pass in both modes.

Design (shared, both modes):
- Extract one shared motion declarations computation (Rust template::motion + matching client vdom.motionVNode) returning the deterministic declaration list already built today (initial opacity/transform + --insular-motion-dash-to / offset-path / offset-distance / --insular-motion-path-to).
- Both modes still emit the same canonical data-insular-motion config JSON (runtime needs durations/variants/gestures), the same SVG attributes (data-insular-motion-draw, pathLength, stroke-dasharray, stroke-dashoffset) and the same reduced-motion/noscript safety <style> block.
- inline mode: declarations emitted as style="..." merged with caller style (current behavior).
- stylesheet mode: no motion style= attribute; emit data-insular-motion-style="<id>" where <id> is a stable short hash (e.g. FNV-1a 64 hex) of the declaration block itself, so elements/pages sharing initial declarations share one rule; caller style="..." is left untouched. Dedicated data attribute avoids interference with dynamic class normalization.
- Client parity: motionVNode computes the same data-insular-motion-style id from the same declaration string (identical hash helper in Rust and TS with parity tests) so hydration attribute diff matches.

Stylesheet emission:
- Extend the existing per-page motion scan (site/build/motion_bundles.rs) to collect declarations per page, sort rules by id, and emit CSS rules like [data-insular-motion-style="<id>"]{...}.
- Emit as a per-page hashed asset motion-<hash>.css linked in <head> (same pattern as insular-tokens.css / motion-<hash>.js), deduped across identical pages, or a deterministic <style data-insular-motion-styles> head block; no asset/rule when a page has no motion. Add a CSS asset size budget and measured numbers.
- Safety rules ([data-insular-motion]:not([data-insular-motion-ready]) with !important) still override the generated rule for reduced motion / no-JS.
- ViewEngine/dynamic SSR hosts: pages rendered per-request cannot precompute a static CSS asset per content; have page rendering emit a per-response <style> block from the rendered motion configs when stylesheet mode is active (so one setting works for build and dynamic hosts), or document/verify the chosen fallback.

Runtime and edge cases:
- Keep animation logic unchanged; runtime writes inline values while animating (inline > generated rule) and on mount in stylesheet mode applies the initial declarations inline from config so fragments swapped via bridge/SSR hosts without a matching stylesheet rule still start correctly.
- Author CSS can override initial motion values in stylesheet mode before JS runs.

Tests/docs:
- Table tests for config parsing/default/diagnostics; SSR and vdom parity for both modes; deterministic CSS rule ordering and dedup; no motion style= in stylesheet mode; same ids across Rust/TS; reduced-motion and noscript e2e per mode; fragment swap correctness; author CSS override e2e; budgets updated with measured sizes.
- Update docs (components motion section, README, config table), PLAN §11 decision row (records stylesheet default and inline exception) and research/svg-motion.md/motion-components.md notes.
- No new dependencies. Run full ./scripts/check.sh.
