+++
id = "insular-0198"
title = "Motion style delivery modes: generated per-page stylesheet (default) and inline"
state = "done"
owner = "opencode"
attempts = 1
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

## Done evidence

Motion styles default to generated per-page stylesheet with inline opt-in; SSR/client parity, e2e both modes, docs and gate green

## Done evidence

- **Config:** `SiteConfig.motion.styles` is a typed `MotionStyleMode` enum (`Stylesheet` default, `Inline` opt-in) parsed from `insular.json` `"motion": { "styles": ... }`; invalid shape/value diagnostics name `motion`/`motion.styles` and collect with other findings in key order. Config table docs updated in README, `plan/cli.md`, `plan/contract.md`, and `docs/build-pipeline.md`.
- **Shared declarations + parity:** `insular_core::template::motion::motion_declarations` / `motion_style_id` (FNV-1a 64 hex) match `vdom.motionVNode` / `motionStyleId`. Stylesheet mode emits `data-insular-motion-style="<id>"` with no motion `style=` and caller `style` untouched; inline mode keeps merged inline declarations. `render_element` defaults to stylesheet and `render_element_with_mode` supports both; template `Context` carries `motion_styles`.
- **Build emission:** per-page motion scan collects sorted, deduped declaration rules; content-hashed `motion-<hash>.css` assets are deduped across identical pages, linked first in `<head>` before author stylesheets, and omitted when a page has no motion declarations. Safety `<style>`/`<noscript>` rules still use `!important`. `MOTION_CSS_ASSET_BUDGET` = 2048 B; measured 288 B for a representative three-rule asset and 84 B for a single motion-card rule.
- **ViewEngine/gallery:** `ViewEngine` page/content/file rendering emits per-response `<style data-insular-motion-rules>` in stylesheet mode (inline mode emits inline styles only); gallery previews inject the same rule block. Generated HTML island views pass `"inline"` and TSX client modules/islands call `setMotionStyleMode("inline")` in inline mode.
- **Runtime:** mount applies initial declarations inline from config including path `--insular-motion-dash-to`/`--insular-motion-path-to`, `offset-path`, and `offset-distance`, so bridge/SSR fragments without a matching stylesheet rule start correctly; animation logic is unchanged and inline values override generated rules.
- **Tests:** Rust tests cover config defaults/parsing/diagnostics, declaration/id vectors, both render modes, stylesheet collection sorting/dedup/empty/invalid cases, rule injection ordering, CSS budget, build emission/dedup/inline mode/author ordering/collision/write errors, ViewEngine per-response rules and island view mode, TSX inline client injection, and gallery parity for `motion-override`/`motion-swap-demo`. JS tests cover FNV vectors, client stylesheet/inline attributes, `setMotionStyleMode`, and path initial declarations. Playwright covers stylesheet initial state, author CSS override, bridge fragment swap, reduced motion, no-JS safety, and inline mode on both Chromium and WebKit.
- **Docs/research:** `docs/components.md` motion section, `docs/islands.md`, `docs/view-engine.md`, `docs/checks.md`, README, `PLAN.md` §11 row 222, `research/motion-components.md`, and `research/svg-motion.md` updated; gallery snapshot updated for the new default.
- **Measured sizes / budgets:** runtime `39,735` B raw / `15,981` B gzip (budget 40 KiB / 16 KiB); HTML island `29,231` / `11,711` (budget 30 KiB / 12 KiB); TSX island `38,466` / `15,392` (budget 39 KiB / 16 KiB); motion worst case `16,112` / `6,646` (budget 16 KiB / 7 KiB); tween-only `9,245` / `3,764`; tween+path `13,578` / `5,390`; salt `20,941` / `10,962` (unchanged). No new dependencies.
- **Gate:** `./scripts/check.sh` passed under the shared gate lock (fmt, clippy workspace/server/email, workspace/server/email tests, docs, machete, audit, coverage 100% lines/functions, builds, CSS checks, runtime/salt/e2e checks, example site check, fresh scaffold check). E2E: 142 passed, 34 skipped (Chromium/WebKit). No remaining blockers.

GLM review: PASS (no blocking defects). Merged at 7db0d49; merged-main full ./scripts/check.sh green; worktree removed.
