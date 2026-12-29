# 002: TSX lowering to Insular HTML and salt

## Question

Can a typed TSX component (props, `state: { initial, variants }`, pure `render`, `salt`/`bridge` props) lower to the exact markup the Insular template for the same component produces, plus the salt/bridge attributes — proving TSX is authoring syntax over the existing render path, not a second runtime?

## Approach

`StatusRow.tsx` is compiled with `tsc` (`--jsx react --jsxFactory h --strict`) to CommonJS; `scripts/render.cjs` supplies a tiny `h()` -> HTML serializer that emits class arrays, `salt` as `data-insular-salt-<event>` JSON and `bridge` as `data-insular-bridge-link` JSON. The 4 matrix cells (2 fixtures x 2 states) are rendered from the compiled component and compared (normalised core markup, ignoring the added `data-insular-*` attrs) against the spike-001 snapshots produced by the real Insular template interpreter. A negative compile test removes a variant from `variants` and requires `tsc` to fail.

Run: `./run.sh`.

## Verdict: VALIDATED

- All 4 cells match spike-001 core markup byte-for-byte after whitespace normalisation.
- Salt click, bridge link, focused-leaf class and stringified `aria-expanded` are emitted from TSX props.
- Transition closure holds for every `variants` entry x transition (toggle, focusLeaf, openDetails): results are a valid state or a bridge command.
- Interaction check: `initial` -> `toggle` renders the same markup as the `expanded` cell.
- The `MissingTreeItemKind` assertion rejects a `variants` list that omits a variant kind at compile time.

### Caveats
- The lowering here is a demonstration serializer (`h`), not a production compiler pass; TSX expressions are limited to arrays/objects/strings/maps, no hooks or arbitrary side effects.
- `salt`/`bridge` encoding is the spike's JSON shape; the real compiler must match Insular's exact attribute grammar (single-quoted salt JSON, escaped bridge JSON).
- Whitespace normalisation used for comparison; byte equality would require the compiler to mirror template whitespace.

## Rust toolchain validation (tsrs + oxlint on oxc)

`run.sh` also validates the Rust-side tooling on the same component:
- `tsrs 7.1.0` (TypeScript 7.1.2 port) accepts `StatusRow.tsx` and rejects the missing-kind variant with `TS2322`, matching `tsc --noEmit`.
- `oxlint` 1.100 (oxc parser) with `--type-aware --type-check --deny-warnings` parses and type-aware-lints the TSX cleanly, and rejects a deliberate lint violation fixture.
- Setup: `npm install` in this directory installs `tsrs` and `oxlint` (dev-only; node_modules ignored).

## Builder API implemented in the spike

`runtime.ts` now provides `state<State>()({ initial, variants })` (compile-time variant-kind coverage, initial membership in variants, runtime initial check) and `defineComponent({ name, state, transitions, render })` returning a descriptor exposing `.name`, `.state.variants`, `.transitions`, `.render`. `StatusRow.tsx` uses the builder object form with `transitions` checked via `satisfies Transitions<Props, State>`; `render.cjs` asserts the descriptor metadata. `run.sh` additionally proves tsc and tsrs reject `type-negatives/BadTransition.tsx` (invalid transition return), `BadName.tsx` (missing name) and `BadInitial.tsx` (initial not in variants).
