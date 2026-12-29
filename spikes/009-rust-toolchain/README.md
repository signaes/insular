# 009: Rust-only type and lint path for TSX components

## Question

Can the type gate and component-model lint run entirely on the Rust toolchain — `tsrs_cli` (Rust port of TypeScript) for type checking and an `oxc_parser`/`oxc_ast_visit` linter for component rules — without npm wrappers?

## Prerequisite

`cargo install tsrs_cli --version 7.1.0 --locked` (builds in ~1m, needs rustc 1.100; installs binary `tsrs`). `run.sh` accepts `TSRS_BIN` or `tsrs` on PATH.

## Approach

- **Type gate**: `tsrs_cli` (`Version 7.1.2 (tsrs 7.1.0, microsoft/TypeScript@715a8bf8d11b)`) checks `components/counter-card.tsx` and rejects the builder negative fixtures (`BadMissingVariant` TS2322, `BadTransition` TS2322, `BadName` TS2741, `BadInitial` TS2322).
- **Component lint**: `spike-oxc-lower --lint-components` parses TSX with oxc and enforces:
  - every `salt` action name must be declared in the component's `transitions` (resolves inline `transitions` objects and top-level `const transitions = {...} satisfies ...`),
  - React-style hooks (`useState`, `useEffect`, `use*`) are rejected in components (use `defineComponent` state/transitions),
  - `bridge` object shape: only `target`/`swap`/`history`/`url`, literal strings, required `target`/`swap`/`history`, swap in `innerHTML|outerHTML|morph`, history in `push|replace|none`.
  Negative fixtures `BadSalt`, `BadHook`, `BadBridge` are rejected with named diagnostics; `counter-card.tsx` passes.

Run: `TSRS_BIN=/path/to/tsrs ./run.sh`.

## Verdict: VALIDATED

All checks pass (see `run.sh` output):
- `PASS tsrs_cli (Version 7.1.2 ...) accepts the valid component`
- `PASS tsrs_cli rejects type-negatives/BadMissingVariant.tsx (TS2322)` + BadTransition (TS2322), BadName (TS2741), BadInitial (TS2322)
- `PASS oxc component lint accepts the valid component`
- `PASS oxc component lint rejects BadSalt / BadHook / BadBridge` with specific diagnostics.

### Notes
- Earlier spikes validated diagnostic parity with `tsc`/npm `tsrs` and `oxlint --type-aware --type-check`; this spike proves the Cargo-only path for type checking and domain lint rules.
- `tsrs_cli` compile time and binary size are the cost of avoiding Node; oxlint remains useful for generic rules if desired.
- Lint rules are currently syntax-level (oxc AST): they do not type-check; `tsrs_cli` remains the type gate.
