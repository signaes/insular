+++
id = "insular-0114"
title = "Report invalid component config instead of defaulting to global scope"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-24T15:43:02Z"
+++

GEN-02, GEN-06. crates/insular-core/src/template/component_config.rs:45-79: load/parse return ComponentConfig::default() on unreadable file, invalid JSON, non-object JSON, or unknown css.scope, and unwrap_or_default() silently turns an invalid scope into CssScope::Global (tests even assert ignores_unknown_scope). An unknown name must be an error naming it, never a silent default. Conforming: load returns Result<ComponentConfig, ComponentConfigError> (missing file still Ok(default)); malformed JSON, wrong field type, unknown scope, and unknown keys return typed errors that the analyzer reports with file:line:col. Verify with table tests for valid/missing/malformed/unknown-scope config and an analyzer test that a bad card.config.json produces a diagnostic; run cargo test -p insular-core.

## Done evidence

Typed ComponentConfigError with located findings; analyzer diagnostics and tests

- Implemented `component_config::load -> Result<ComponentConfig, ComponentConfigError>` in `crates/insular-core/src/template/component_config.rs`; missing files still return `Ok(default)`, while unreadable/non-UTF-8 files, malformed JSON (`JsonError` variant with byte offset mapped to line/column), non-object roots, wrong field types, unknown keys (top-level and nested `css.*`), and unknown `css.scope` values return typed, located findings collected in deterministic key order. Removed the old `unwrap_or_default`/ignore behavior and the `ignores_unknown_scope` test; no new dependencies.
- Analyzer (`compute_scope_class` and all import/versioned callers) converts config errors into located diagnostics pointing at the config file (`path:line:column`) through `ComponentConfigError::diagnostics()` instead of silently using `CssScope::Global`; all findings for one config are reported in one pass.
- Tests: table tests in `component_config.rs` for valid/missing/malformed/non-object/unreadable/wrong-type/unknown-scope/unknown-key/escaped-key/multi-finding/display-writer cases, plus `invalid_component_config_reports_located_diagnostics` in `analyze/tests/component.rs` covering bad `card.config.json` through `analyze` with exact config path, line/column, and multiple findings. `cargo test -p insular-core` passed (372 tests); component_config coverage 100% lines/functions.
- Docs updated: `README.md`, `crates/insular-cli/docs/components.md`, and `crates/insular-cli/docs/patterns.md` state that config is optional, only `css`/`css.scope` are valid keys, and invalid configs fail with located diagnostics instead of defaulting to global scope.
- Gate: ran full `./scripts/check.sh` serialized under `/tmp/insular-gate.lock`: exit 0, including workspace tests, clippy, docs, machete, audit, coverage 100% lines/functions, CSS checks, all JS package checks/tests, and example/site CLI build checks.
