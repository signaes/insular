# 010: Unified TSX component model, pipeline and manifest (card 0145)

## Model decisions (consolidating spikes 001-009)

- **Component**: `defineComponent({ name, state, transitions, render })` returns a plain descriptor exposing `.name`, `.state`, `.transitions`, `.render`. Components also default-export the descriptor for TSX imports.
- **Props**: declared as a TypeScript `Props` type; fixtures live in `fixtures/<component>.json` and are validated against required props.
- **State**: `state<State>()({ initial, variants })` is the only state source: compile-time checks reject variants missing a state `kind` and an initial value not in variants; runtime check guards initial membership. `State` is a kind-discriminated union of JSON values; `variants` are representative states (one or more per kind) and the matrix source.
- **Transitions**: named functions `({ state, props, event }) => State | BridgeCommand`, checked with `satisfies Transitions<Props, State>`; bridge commands carry `{ target, swap, history, url? }`.
- **Render**: pure `(props, state) => VNode` via classic `h()` JSX; no hooks, no clock/locale/random/env, no side-effectful imports. Salt/bridge are declared as typed props in JSX (`salt={{ click: "transitionName", arg }}`, `bridge={{...}}`).
- **Runtime boundary**: the compile/evaluation steps run on the Rust toolchain where it fits (`oxc` parser/transformer/codegen for lowering, `tsrs_cli` for type checking, `oxc` AST visitors for component lint and purity/import boundaries, `oxc` static template codegen for HTML→JS views). Build-time JS evaluation and browser island bundling run under a pluggable Node/Deno runtime adapter; the served runtime is Rust + precompiled browser JS only.
- **Interop**: TSX imports TSX components and Insular HTML components; HTML templates import TSX islands via `<link rel="insular-import" href="{{ components('name.tsx') }}">` at build time (generated HTML component templates + island adapters).

## Pipeline stages (prototype: `scripts/build-model.mjs`)

1. **Lower** TS/TSX → ESM with `spike-oxc-lower` (classic JSX `h` pragma, relative `.js`/`.html` specifier rewriting).
2. **Boundary checks**: `--check-imports` (no Node built-ins or side-effect-only imports), `--check-purity` (no clock/random/locale/env/impure calls), `--lint-components` (salt actions must be declared transitions, no hooks, bridge shape).
3. **Type check**: `tsrs_cli -p .` when available (`TSRS_BIN` or PATH); skipped with a note otherwise unless `REQUIRE_TSRS=1`.
4. **Manifest**: import lowered descriptors and emit `out/components.json` with schemaVersion, generator, typeChecked, and per component: name, source, export, props schema (name/optional/type), state `{ initial, variants }`, transition names, fixture file/presets. Manifest is byte-deterministic (checked by rebuilding).
5. **Evaluation/bundling** (follow-ups): Node/Deno adapter renders matrix cells; Rolldown bundles islands; asset manifest wiring.

## Status

`./run.sh` with `TSRS_BIN=/path/to/tsrs` runs all stages on `counter-card.tsx` (stateful) and `price-tag.tsx` (stateless):
`PASS oxc lowered...`, `PASS import boundary...`, `PASS purity...`, `PASS component lint...`, `PASS tsrs type check...`, manifest assertions, `PASS manifest is byte-deterministic`.

## Open questions / next tests
- Stable prop schema extraction (regex prototype parses `export type Props`; production should use oxc AST/type checker).
- Island runtime contract: map salt events to transitions (`msg.type`/dataset args) and props forwarding during hydration; asset manifest integration.
- Client model enforcement: pure render plus transition return typing; effects list remains deferred.
- Matrix generation and transitions-between-cells live in spike 011 (card 0146); standalone pilot is card 0147.
