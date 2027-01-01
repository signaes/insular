+++
id = "insular-0117"
title = "Return a typed error from gallery asset loading"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-24T15:43:02Z"
+++

RUST-03. crates/insular-cli/src/gallery/assets.rs:13,20: read_asset and compile_or_read_js return Result<Vec<u8>, String>, breaking the typed CliError convention used by the rest of the CLI. Conforming: return Result<Vec<u8>, CliError> (or a small gallery error type with source) and format diagnostics from Display; keep asset problems collected as strings only at the gallery edge. Verify by compiling with the server feature and running cargo test -p insular-cli --features server.

## Done evidence

Return typed CliError with source from gallery read_asset and compile_or_read_js; add tests and pass full gate

- **Implementation:** `crates/insular-cli/src/gallery/assets.rs` now returns `Result<Vec<u8>, CliError>` from `read_asset` (I/O failure preserved via `CliError::read`) and `compile_or_read_js` (TypeScript compile failure preserved via `CliError::with_source` with `TsCompileError`). `plan_island_assets` and `collect_self_island_assets` convert typed errors with `Display` only when collecting string diagnostics at the gallery edge; no `Result<_, String>` remains in the module.
- **Tests:** `crates/insular-cli/src/gallery/tests/assets.rs` covers successful reads/JS/TS compilation, missing CSS/JS/TS read errors, and malformed TS compile errors, asserting both the `Display` message and the preserved `source()` downcast (`std::io::Error`, `TsCompileError`). `cargo test -p insular-cli --features server` passed (328 tests).
- **Docs:** Internal error-typing refactor with unchanged user-facing messages; no user docs or PLAN changes required.
- **Gate:** Full `./scripts/check.sh` serialized under `/tmp/insular-gate.lock` exited 0 (fmt, clippy workspace/server, workspace/server tests, docs, machete, audit, coverage 100% lines/functions, CLI builds/checks, JS runtime/salt/e2e checks, example site check, scaffold smoke).
