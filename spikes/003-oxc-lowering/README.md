# 003: oxc lowering with pluggable JS runtimes

## Question

Can the TSX lowering and type gate run on the Rust toolchain (oxc + tsrs), while Node (or another JS runtime) only executes the compiled component for static rendering and oxlint handles linting?

## Approach

- `src/main.rs` is a Rust binary depending on oxc crates pinned to the same `0.96.0` versions insular uses (`oxc_parser`, `oxc_semantic`, `oxc_transformer`, `oxc_codegen`, `oxc_span`, `oxc_allocator`). It parses TSX/TS, strips types, lowers JSX to classic `h()` calls (`JsxRuntime::Classic`, pragma `h`), rewrites `./runtime` specifiers to `./runtime.js`, and emits ESM JS.
- `scripts/eval.mjs` is runtime-agnostic ESM: it installs the `h()` -> HTML serializer and evaluates the compiled component, comparing the 4 matrix cells to the spike-001 snapshots, checking salt/bridge attributes, transition closure, the initial->toggle interaction and descriptor metadata. Run with Node or Deno.
- `tsrs 7.1.0` type-checks `StatusRow.tsx`, rejects the missing-variant copy and rejects the builder negative fixtures; `oxlint` 1.100 with `--type-aware --type-check --deny-warnings` lints the TSX using Node tooling. Both are dev-only npm installs here; `tsrs_cli 7.1.0` is also published as a Rust crate (`cargo install tsrs_cli`, needs rustc 1.100) while oxlint's library crate is not on crates.io.

Run: `./run.sh` (uses `CARGO_TARGET_DIR` if set, else builds into `target/`).

## Verdict: VALIDATED

- oxc lowered TSX to JS `h()` calls with types stripped, no JSX leaking into output.
- The same generated JS renders identical matrix cells under Node and Deno (`out/cells/*.html`), proving the runtime boundary is just an ESM module plus a serializer.
- tsrs and oxlint both accept valid TSX and reject their negative fixtures.

### Where Node still wins
- Executing the component (render/transitions) is trivial via ESM under Node/Deno; avoiding it would need an embedded JS engine (`boa_engine`/`rquickjs`) or a Rust expression interpreter.
- oxlint/lint is Node-distributed (or git/vendored crate), and the tsrs npm package bundles the Rust binary; for a fully Cargo-only build, `tsrs_cli` covers type-checking and a small oxc AST visitor can cover our component-specific lint rules.
