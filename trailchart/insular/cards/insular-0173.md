+++
id = "insular-0173"
title = "Seed TSX island state from the server-rendered state"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-31T14:58:58Z"
+++

The server renders a TSX component from its explicit `state` prop (a page can pass `state="{{ state }}"`) and serializes component props including `state` into `data-insular-props`, but generated island modules hardcode `state: component.state.initial` (`crates/insular/src/site/tsx/pipeline.rs`). An islanded stateful component therefore hydrates the initial state over server-rendered state, causing hydration mismatches or wrong panels. See research/tsx-declarative-bindings.md (Findings 4 and 6, slice 3).

Scope:
- Choose one documented rule to carry server-rendered state into the island (e.g. use the serialized `state` entry already present in island props, or a dedicated serialized state attribute) and make generated `init` seed model state from it, falling back to `state.initial` when absent.
- Keep user props separate from the state slot, or document the reserved `state` prop if it stays in `props`; apply the same rule to both client mount paths (`island.ts` and `component.ts`/autoMount) and to `data-insular-props` generation (`insular-core/src/template/render/component.rs`).
- Do not break static builds or host-rendered pages (peninsular/ViewEngine); keep determinism and existing HTML unchanged when server state equals initial state.
- Tests: TSX site build test where the page passes a non-initial state to an islanded component, asserting rendered HTML, island props, and hydration with no `insular:hydration-mismatch` event and preserved markup; default-state test unchanged.

Done when: an islanded component with non-initial server state hydrates in place without mismatch and the DOM keeps the server markup; the default path is unchanged; `./scripts/check.sh` is green.

## Done evidence

Seeded TSX island state from reserved props.state in generated island init plus mountTsxComponent/autoMountTsxIslands with state.initial fallback; build + runtime tests pass; ./scripts/check.sh exit 0 (100% lines/functions).
