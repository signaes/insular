+++
id = "insular-0168"
title = "Compile and run Insular-only TSX with a Rust-only TypeScript toolchain"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-30T14:47:41Z"
+++

Goal: make Insular-only TSX components compile, type-check, and execute at build/test time using only Rust, without requiring Node.js, Deno, npm, or tsc on PATH. This is the Rust compiler/runtime track for the TSX component model.

Context today:
- TSX lowering in crates/insular/src/site/tsx (lower.rs, pipeline.rs, template.rs) already uses the oxc Rust crates (oxc_parser/oxc_transformer/oxc_codegen/oxc_semantic/oxc_syntax) to parse/lower TSX to JS and an Insular HTML template.
- crates/insular/src/ts_compile.rs uses oxc_transformer to transpile .ts component siblings; crates/insular/build.rs uses oxc_transformer to regenerate crates/insular/js/{runtime,salt}/dist.
- The browser runtime (islands, salt, diffpatch) is already embedded JS shipped from Rust; no build-time Node/Deno runtime dependency is intended for CLI users.
- TSX components import defineComponent and state explicitly from @insular/runtime (alpha9 generated .insular/*.d.ts + tsconfig for editors); versioned TSX packaging/add/clone landed in alpha10.
- Prior art: spikes/009-rust-toolchain (tsrs_cli + oxc lint path), spikes/013-types-sidecar, and PLAN decisions 66/68 (embedded JS runtime built with oxc).

Scope:
- Provide a Rust-only TS/TSX compile + build-time evaluation path for Insular TSX components: no Node.js/Deno/npm subprocesses for insular check, build, or test of insular-only TSX (including fixtures, initial state variants, transitions and manifest extraction).
- Module resolution is deliberately Insular-only: allow @insular/runtime (the Insular runtime contract/type declarations) plus relative imports among component/helper .ts/.tsx/.json files inside the site; explicitly reject imports from node_modules, bare npm package specifiers, and bundler-style package resolution with a clear diagnostic. No support for importing from node_modules is a requirement, not a limitation.
- Type checking: either a Rust-native TS type checker / tsrs integration capable of checking the Insular TSX subset (props, state union, transitions, render lowering, JSX intrinsic elements, relative imports, generated @insular/runtime declarations) or an equivalent Rust semantic pass invoked by insular check/lsp; errors must be source-located diagnostics and must not require tsc or npm.
- Build-time JS evaluation: choose and integrate a Rust-embedded JS engine or Rust evaluator for component modules/transitions/JSON imports used by lowering tests and insular test; evaluate determinism, sandboxing (no filesystem/network beyond declared files), binary/package size, and maintenance cost. The browser runtime remains the existing small JS runtime.
- Keep --no-default-features hosts building (oxc and any engine stay behind the site feature or a dedicated feature); keep the 100% line/function coverage gate and existing output byte-parity/determinism.
- Update docs (README, components guide, TSX authoring/types sections) to describe the Rust-only toolchain and the no-node_modules import boundary.

Acceptance:
- A site with Insular TSX components (state, transitions, island invocation, relative TSX child imports, JSON imports, versioned TSX component) passes insular check, build, and test with node, deno, npm, and tsc absent from PATH.
- An import from node_modules or a bare package specifier fails with a clear diagnostic.
- Generated output matches current oxc lowering output (fixtures/snapshots unchanged) and the full gate is green.

## Done evidence

Rust-only TSX toolchain implemented: module boundary, deterministic evaluator, semantic type-check wired to check/LSP; CLI E2E check/build/test passes with empty PATH; ./scripts/check.sh green with 100% lines/functions
