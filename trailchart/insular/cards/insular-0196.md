+++
id = "insular-0196"
title = "Research: tiny TypeScript runtime — Deno building blocks and Bun architecture"
state = "blocked"
blocked_on = "human"
blocked_reason = "Backlog: deferred research (tiny TS runtime: Deno building blocks and Bun architecture); not scheduled for 0.6.0-alpha.14"
created = "2027-01-01T02:48:25Z"
+++

Exploration/research card: evaluate whether insular should build its own tiny TypeScript/JavaScript runtime on top of Deno's open-source building blocks (denoland/deno crates such as deno_core/rusty_v8, deno_ast, deno_graph, deno_ops, deno_runtime, etc.) instead of or alongside the current Rust-only declarative TSX evaluator.

Questions to answer:
- What execution gap would this close? Current TSX support is intentionally a declarative Rust-only subset (manifest/state/transition evaluator + template lowering + semantic typecheck) with no Node/Deno/npm/tsc; arbitrary TS/JS, runtime render/transition execution beyond the subset, plugins, or build-time user code are not supported. Define concrete use cases (e.g. arbitrary TSX logic at build/SSR, email/page/layout TSX, component tests, user plugins) before choosing a runtime.
- Which Deno building blocks are suitable and what is each one's cost? Compare deno_ast (parsing/transpiling only; overlap with existing oxc), deno_graph (module graph/resolution; strict Insular boundary may make it unnecessary), deno_core + rusty_v8 (embedded V8 isolate/ops/snapshots; binary size, compile time, target/platform and MSRV constraints, licensing/supply-chain), deno_ops/deno_runtime extras. Measure rough binary/crate/build impact and minimum dependency surface if feasible in a spike.
- Constraints/principles: insular-core stays dependency-free; no Node/npm requirement; deterministic byte-identical builds/snapshots; sandboxed execution with explicit permissions only (no filesystem/network/clock/randomness unless declared); error mapping to file:line:col diagnostics; no panics; cross-platform CI (macOS/Linux/Windows, x86_64/aarch64) and cargo publish/crate size; MSRV 1.99.1; any new dependency requires a trailchart card and PLAN §11 decision + plan/architecture.md allowlist; does V8 violate the "small, deterministic, no heavy runtime" product identity?
- Compare alternatives: keep/extend the focused Rust declarative evaluator (favored default), Deno building blocks, QuickJS/boa/WASM JS engine, a separate optional runtime feature/tool (not linked into default insular/CLI), or delegating arbitrary JS to the browser/Node/Deno externally.
- If Deno blocks are promising, sketch a tiny runtime architecture: parser/transpiler -> bounded isolate with host ops for JSON/template value bridge -> deterministic compilation cache/snapshot -> diagnostic mapping, and a minimal prototype scope; otherwise record why not and what narrower slice could still use individual Deno crates (e.g. parser only) without a V8 runtime.

Deliverable: a research note in research/ (options, facts, costs, risks, recommendation, deferred slices), PLAN §11 row if a durable decision is reached, and a concrete implementation follow-up card only if the spike justifies it. Do not add runtime dependencies without the dependency decision/allowlist update.

Acceptance: research note records measured/compared options with a clear recommendation; no default-crate bloat or regressions; ./scripts/check.sh green if any spike code/docs land.

Bun comparison (also research what Bun does):
- Understand Bun's architecture and building blocks: JavaScriptCore (JSC) as the JS engine vs V8/rusty_v8; its monolithic core history (originally Zig/C++, since rewritten in Rust — verify the current architecture, what remains native/C++, and which Rust crates/building blocks are now reusable); single self-contained binary packaging; its own TypeScript/JSX transpiler, bundler and module resolver; npm package manager compatibility; native runtime APIs (Bun.serve, file APIs, etc.); determinism/security model; licensing and platform support; embedding/reuse surface from Rust (is Bun a library or a monolithic binary? are any components reusable, or only conceptual lessons?).
- Compare Deno/V8 vs Bun/JSC vs the embedded alternatives (QuickJS/boa/WASM) and the current Rust-only declarative TSX evaluator on binary size, build complexity, dependency/allowlist impact, MSRV/CI platforms, sandboxing, startup/throughput, ecosystem compatibility, and whether Bun-style single-binary bundling offers lessons even if we do not embed JSC.
- Record concrete findings and a recommendation in the research note: build on Deno blocks, build on JSC/Bun-style pieces, use a small embeddable engine, or keep the focused Rust evaluator; update PLAN §11 if a durable decision is made.
