# Rust-only TypeScript/TSX toolchain for Insular components

Date: 2026-12-31
Status: implemented design record and decision (card `insular-0168`)
Drivers: Insular TSX components must compile, type-check, and evaluate at
build/test time without Node.js, Deno, npm, or tsc on `PATH`.

## Question

Which Rust-only toolchain covers the Insular TSX authoring model — compile,
type-check, module resolution, and build-time evaluation — while keeping the
no-Node guarantee for CLI users, 100% line/function coverage, deterministic
byte-identical output, `--no-default-features` hosts building, and no
`node_modules` dependency?

## Current state (checked before writing code)

- `crates/insular/src/site/tsx/lower.rs` lowers `.tsx` to ESM JavaScript with
  `oxc_parser`/`oxc_semantic`/`oxc_transformer`/`oxc_codegen` (classic `h`
  pragma, fragment `h.fragment`, TypeScript strip); `template.rs` lowers the
  `render` function to an Insular HTML template; `manifest.rs` extracts props,
  state initial/variants, transition names, lifecycle hooks and events;
  `pipeline.rs` composes these for site builds; `authoring.rs` emits
  `.insular/runtime.d.ts`, `.insular/components.d.ts`, and `tsconfig.json`;
  `crates/insular/src/ts_compile.rs` transpiles `.ts` component siblings with
  `oxc_transformer`; `crates/insular/build.rs` regenerates
  `js/runtime/dist` and `js/salt/dist` with oxc plus `oxc_minifier` 0.96.
- `crates/insular/src/site/test_runner/run.rs` renders TSX components from the
  compiled template and state manifest values; no subprocess is spawned for
  `insular check`, `build`, or `test`.
- No module-resolution boundary existed: bare or `node_modules` imports were
  passed through by lowering, and relative imports were not resolved or
  checked against the site root.
- No type checker existed in the Rust path: editor types were generated as
  declarations only; invalid props/state/transitions compiled syntactically.
- Build-time evaluation was literal-only in `manifest.rs` (`parse_value`);
  state initial/variants could not reference top-level constants or relative
  JSON imports, and transitions were never evaluated at build/test time.

## Options weighed

### Compile

| Option | How | Verdict |
|---|---|---|
| Keep oxc crates | `oxc_parser`/`oxc_transformer`/`oxc_codegen` already in `insular` behind `site` and used by `build.rs` | **Chosen**: already Rust-only, deterministic codegen, no new dependency, output parity preserved |
| Embedded Node/Deno | spawn `deno`/`node` to compile | **Rejected**: breaks no-Node guarantee for CLI users and adds process/env nondeterminism |
| Another Rust transpiler (`swc`) | new dependency with native/allocator surface | **Rejected**: duplicate parser/transformer stack for no capability gain |

### Module resolution boundary

| Option | How | Verdict |
|---|---|---|
| Node/bundler-style resolution | walk `node_modules`, bare package names, exports maps | **Rejected by requirement**: `node_modules` is out of contract; silent package resolution makes builds machine-dependent |
| Insular-only boundary | allow only the `@insular/runtime` contract specifier plus relative imports inside the site root (`.ts`/`.tsx`/`.json`, plus `.html`/`.svg` child components and already-emitted `.js`); reject bare/scoped packages, `node_modules` paths, absolute/file/URL specifiers, unsupported extensions, and paths escaping the site root with a located diagnostic naming the specifier | **Chosen**: deterministic, auditable, explicit error instead of silent fallback; matches how browser import maps resolve `@insular/runtime` |

### Type checking

| Option | How | Verdict |
|---|---|---|
| `tsrs_cli` integration | vendored/binary Rust port of tsc (`spikes/009-rust-toolchain`) | **Rejected as practical dependency**: `tsrs_cli` 7.1.0 needs rustc 1.100 (workspace MSRV is 1.99.1), is installed as an external binary (`cargo install`), adds a large compiler/type-lib dependency and binary/compile cost, and its internals cannot be covered at the 100% line/function gate |
| Full TypeScript checker from scratch | new dependency / enormous type engine | **Rejected**: out of proportion to the Insular-only TSX subset and creates a maintenance fork |
| Rust semantic pass over oxc AST | a focused `site/tsx/typecheck` pass that parses with existing oxc crates and checks the Insular contract: module boundary + relative import resolution, `@insular/runtime` exports, `Props` type literal props, `state<State>()` initial/variants vs the state union (including discriminant coverage), transition return types (`State`, `{state, effects?}`, `{bridge, effects?}`), render component tags/imports and child props, plus render lowering via `lower_template`; every finding is a `file:line:col` diagnostic collected in one pass | **Chosen**: zero new dependencies, deterministic, fully testable at 100% coverage, exactly matches the documented Insular TSX subset, callable from `insular check` and the LSP |

The semantic pass is intentionally a contract checker for Insular TSX, not a
complete TypeScript implementation. Unsupported TypeScript type syntax degrades
to `unknown`/`any` rather than producing false diagnostics, while the rules the
runtime and lowering depend on (props, state union and variants, transitions,
render/JSX, imports) are checked.

### Build-time evaluation

| Option | How | Verdict |
|---|---|---|
| `boa_engine` or `rquickjs` | full JS engine embedded in the CLI | **Rejected**: large dependency tree (rquickjs adds native/C build; boa is a big pure-Rust engine), megabytes of binary/package size, nondeterministic host globals unless carefully sandboxed (no FS/network/clock/random), huge untestable surface for the 100% coverage gate and high maintenance cost just to run declarative state/transition code |
| Rust evaluator for the declarative TSX subset | pure interpreter over the oxc AST for constant/JSON-backed values and transition handlers, with an explicit value model (`TsxValue`), injected JSON import reader, and a deterministic step budget; no filesystem/network/clock/random access, no arbitrary calls/proxies | **Chosen**: zero new dependencies, deterministic and replayable, trivially sandboxed (only declared relative JSON imports and explicit context `{state, props, event, arg}`), tiny binary impact, fully coverable with table-driven tests |

Evaluation determinism and sandboxing rules:

- Values are the existing `TsxValue` model (JSON-compatible, sorted object keys,
  numbers preserved as source text), so output is byte-identical across runs
  and platforms.
- Only relative `.json` imports inside the site are read, through the same
  module-resolution boundary as compilation; no env, clock, network, or
  `node_modules` access exists in the evaluator.
- Expressions are a closed set (literals, unary/arithmetic/comparison/logical,
  ternary, template literals without arbitrary calls, member/index access,
  object/array literals, identifiers bound to top-level constants or imported
  JSON, transition context). Unsupported syntax returns a located error; an
  evaluation step budget rejects adversarial deep/cyclic inputs instead of
  recursing or looping forever.
- Transition handlers evaluate pure functions in the documented
  `{state, props, event, arg}` context and return a plain next state or a
  `{state, effects?}` / `{bridge, effects?}` wrapper, matching the runtime
  contract.

## Feature gating and compatibility

- All new modules live under `crates/insular/src/site/tsx/`, which is behind
  the existing `site` feature; `insular --no-default-features` keeps building
  without oxc or any evaluator dependency.
- No new Cargo dependency is introduced: oxc crates are already allowed for
  `insular` behind `site` (dependency allowlist in `plan/architecture.md`);
  the type checker and evaluator use only those crates and the standard library.
- Lowered JS, templates, manifests, `tsx/components.json`, and snapshots stay
  byte-identical; the evaluator extends build-time state extraction without
  changing previously accepted output.

## Decisions recorded

- PLAN §11 decision 196 (2026-12-31): Rust-only TSX toolchain — oxc compile,
  Insular-only module boundary (`@insular/runtime` + relative site imports;
  bare/`node_modules` rejected), Rust semantic type-check pass invoked by
  `insular check` and the LSP, and a deterministic Rust evaluator for
  build-time state/transition evaluation; no embedded JS engine and no
  `tsrs_cli` dependency.
- Dependency allowlist (`plan/architecture.md`): no engine/type-checker
  dependency added; note that `oxc_ast`/`oxc_syntax` (already present in
  `crates/insular`) are part of the allowed `site`-gated oxc set, and that the
  upcoming engine/type-checker entries are not needed because both are
  implemented in-crate over oxc.

## Implementation outcome

- Module boundary: `site/tsx/resolution.rs` classifies and resolves specifiers
  (including recursive helper-module graph validation) with located findings;
  `compile_components_in_site`, the test runner, and `typecheck_components`
  bound relative imports to the site root.
- Evaluator: `site/tsx/eval.rs` (`eval/expr.rs`, `eval/ops.rs`) evaluates
  constant/JSON-backed state specs and transition handlers with a 4096-step
  budget; `extract_manifest` uses it so `insular check`, `build`, and `test`
  see JSON-imported/constant state initial and variants identically.
- Type checker: `site/tsx/typecheck.rs` (`typecheck/types.rs`,
  `typecheck/checks.rs`) parses the semantic TS subset over `oxc_ast`, collects
  findings across all components in stable order, and is wired into
  `Site::check` and `insular-lsp` diagnostics; `parse_document` treats `.tsx`
  as non-template.
- Acceptance evidence: CLI test
  `rust_only_tsx_toolchain_runs_check_build_and_test_without_node_tools` runs
  check, build (island + state + transitions + relative TSX child + JSON import +
  versioned TSX), and test/verify with `PATH` set to an empty directory and also
  asserts bare and `node_modules` imports fail with clear diagnostics.
