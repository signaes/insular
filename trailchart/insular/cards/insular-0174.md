+++
id = "insular-0174"
title = "Transition effects channel and one island mount runtime"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-31T14:58:58Z"
+++

TSX transitions can only return a next state or `{ bridge }`; the generated island adapter discards `IslandEvent` (`island.ts` already executes task/emit/focus/batch/interval/animation-frame) and `mountTsxComponent` (`component.ts`) runs no island events, so components like studio_shil's editor must mutate DOM imperatively for focus, timers, fragment swaps, history and storage. See research/tsx-declarative-bindings.md (Layer 2, slice 2).

Scope:
- Extend `TransitionResult<State>` to accept `{ state, effects? }` and `{ bridge, effects? }` in addition to a plain `State`; define a typed `Effect` union: focus/select, scrollIntoView, after(ms, action[, arg]), animationend(selector, action), request (reuse `bridge.ts` submit/swap/history with `X-Insular-Bridge` and form encoding), history push/replace, storage set/remove, emit; expose ergonomic constructors from `@insular/runtime` and mirror the types in generated `.insular/runtime.d.ts` (`authoring.rs`).
- Map effects through the generated TSX island adapter (`crates/insular/src/site/tsx/pipeline.rs`) and extend `IslandEvent`/`runIslandEvent` (`js/runtime/src/island.ts`) to execute them: `after` timer dispatches the follow-up action into the reducer, `animationend` one-shot listener, request via `bridge.ts`, history, storage, emit; clean up timers/listeners on unmount or superseding transition.
- Fold `mountTsxComponent`/`autoMountTsxIslands` (`component.ts`) onto the same effect executor (or implement identically in both paths) so TSX islands behave the same in static builds and host-rendered pages.
- Document the stale-follow-up guard pattern (a follow-up transition acts only from its expected phase), reduced-motion handling at the effect edge, ordering (effects run after render), and the runtime size budget impact (current headroom ~547 B raw; record a budget decision in PLAN.md §11 if needed).
- Tests: JS runtime unit tests per effect (ordering, failure path, cleanup, stale message), TSX island lowering tests for effects, site/build tests; docs updated.

Done when: a TSX island transition can focus/select, request and swap a server fragment, push history, set state after a timer/animationend and emit events with no imperative DOM writes; both mount paths behave identically; `./scripts/check.sh` is green (with any budget decision recorded).

## Done evidence

Implemented transition effects and one island effect executor: new runtime effects.ts (Effect union + focusOn/scrollIntoView/after/animationEnd/request/submitForm/historyPush/historyReplace/storageSet/storageRemove/emitEvent), Extended TransitionResult {state,effects}/{bridge,effects}; island.ts executes effects with cleanup on unmount/superseding transition and reduced-motion handling; pipeline.rs lowers outcomes via transitionOutcome/transitionEvent and mountTsxComponent shares the executor; authoring.rs mirrors types; bridge request GET/form/history; runtime tests (effects_test.ts, island_effects_test.ts, bridge/component additions) and Rust tsx/build tests; docs updated; budget recorded (PLAN §11 decision 190, raw 60 KiB/gzip 20 KiB, 56028/17486 B observed). ./scripts/check.sh green (100% lines/functions coverage, e2e 108 passed).
