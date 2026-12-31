+++
id = "insular-0170"
title = "Expose lifecycle and custom event hooks to TSX island components"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-30T16:20:57Z"
+++

Goal: let TSX island components declare mount/update lifecycle work and listen to events beyond the built-in salt set, so page-level behaviors (list reorder with drag events, scroll restoration, focusorchestration, submit interceptors) live in the component instead of a separate script or top-level module side effects.

Context today:
- TSX component contracts expose state, transitions and render; the generated island runtime listens only for click, input, change, keydown and submit through salt attributes.
- Drag events (dragstart, dragover, drop, dragend), focusin, scroll and custom DOM events cannot be bound declaratively to TSX transitions.
- Work that needs one-time DOM setup, document-level delegation or cross-island communication (for example, reorder persistence and FLIP preview animation, scroll/focus restoration after fragment swaps, or a selection event emitted by one island consumed by another) currently requires imperative top-level code in an island module or a separate plain script next to the component.

Scope:
- Add declarative lifecycle hooks on defineComponent (for example mount, updated, unmount) receiving props, state, root and a send/dispatch function, with cleanup support.
- Allow declaring additional delegated event names and selectors (native drag/focus/scroll or custom events), routing them through the same transition/state contract as salt events.
- Provide a supported cross-island event/command mechanism (or document emit/listen semantics) so islands can coordinate without document-level globals.
- Keep SSR deterministic, hydration-safe, tree-shaken per declared hook/event, typed through the generated @insular/runtime declarations, and covered by JS runtime + site/TSX lowerer tests and docs.
- Acceptance: a TSX island can perform reorder drag handling, focus/scroll restoration on swap and inter-island selection notification with no top-level DOM side effects and no separate component script; generated output unchanged for components that declare no lifecycle hooks.

## Done evidence

JS runtime lifecycle hooks, delegated events and channels: crates/insular/js/runtime/src/{component,island,effects,channel}.ts + dist; Rust manifest/pipeline/authoring types in crates/insular/src/site/tsx/{manifest,pipeline,authoring}.rs; runtime tests lifecycle_events_test.ts/channel_test.ts, Rust tsx/build tests; docs components/islands/README/PLAN §11 row 191; ./scripts/check.sh exit 0 with 100% lines/functions, 62585 B raw/19180 B gzip
