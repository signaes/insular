+++
id = "insular-0161"
title = "Production island client runtime maturity for TSX components"
state = "done"
owner = "hermes"
attempts = 1
created = "2026-12-29T21:53:49Z"
+++

Build a production island runtime for TSX components: keyed DOM reconciliation preserving input focus/caret/selection, focus restoration and scroll-into-view, modal focus trap/keyboard handling, drag-and-drop reorder hooks, delegated salt/bridge events with payloads and CSRF-safe forms, deterministic hydration; integrate into insular JS runtime and TSX island build with unit/e2e tests.

## Design notes to borrow

- Svelte 5 / Lit template-parts style: compile JSX to static template markup plus dynamic part markers; patch only changed attributes, text and list entries instead of re-rendering innerHTML, so DOM nodes, focus, caret and selection survive updates.
- Vue 3 style: keyed list diffing with patch flags/block tree to skip static subtrees; event delegation on the island root; controlled input/value synchronization after patch; TransitionGroup-style FLIP animation hooks for reorder and enter/leave; hydration mismatch diagnostics.
- Solid/Svelte signals-inspired: transitions already yield a new state; the runtime can derive minimal changed paths (dirty keys) and skip untouched subtrees, while keeping the pure `render(props, state)` contract.
- Built-in directives/actions to cover editor needs: `key` on list items, focus save/restore by `data-focus-key`, `scrollIntoView` with reduced-motion guard, modal focus trap/Escape handling, drag/drop reorder hooks, and CSRF-safe bridge/form submission.

## Done evidence

Production island runtime implemented: keyed diff + focus/selection restore, focus trap/keyboard/Escape, scrollIntoView with reduced-motion, drag reorder listeners, delegated salt/bridge payload handling, CSRF-safe bridge form submission, hydration mismatch diagnostics and TSX island mount/auto-mount; 430 tests pass, lint/typecheck/size checks clean.
