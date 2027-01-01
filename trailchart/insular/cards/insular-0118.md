+++
id = "insular-0118"
title = "Load LSP aliases through the validated config parser"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-24T15:43:02Z"
+++

GEN-03, GEN-06, GEN-09. crates/insular-lsp/src/diagnostics.rs:32-63: load_aliases reads insular.json with serde_json::from_str into serde_json::Value, returns an empty alias map on invalid JSON or non-object shapes, and silently skips non-string alias targets with continue. This reimplements config parsing and turns malformed config into a silent default. Conforming: reuse insular_core/insular site config parsing (or a shared boundary parser) and surface parse errors as LSP diagnostics or a typed error naming the bad key; absent file still yields no aliases. Verify with tests for invalid JSON, non-string alias value, and valid aliases; run cargo test -p insular-lsp.

## Done evidence

LSP aliases load through validated site config parser with typed errors and diagnostics

- **Implementation:** `crates/insular-lsp/src/diagnostics.rs` now loads aliases through `insular::site::config::load(root)`, reusing the validated site config parser (JSON decoding, unknown keys, alias key/value validation, relative and in-root path resolution) instead of ad-hoc `serde_json::Value` parsing and silent skips. `load_aliases` returns `Result<Aliases, ConfigError>`; an absent `insular.json` still yields empty aliases with the default `components/` and `content/` roots. `analyze_document` converts every `ConfigError` finding into a diagnostic at `insular.json:1:1` naming the offending key, and `parse_document` returns `None` on config errors. Precompiled TSX/components, sidecar prop schemas, and MDX precompilation remain unchanged. No new dependencies.
- **Tests:** `crates/insular-lsp/src/diagnostics.rs` tests cover missing config, empty config, valid aliases, normalized relative alias paths, invalid JSON, non-object config, non-string alias target naming `bad`, non-object `aliases`, invalid alias key `button`, escaping path, unknown key, and multi-finding config diagnostics (each finding as its own diagnostic at `insular.json:1:1`, with `parse_document` returning `None`). `cargo test -p insular-lsp` passed (46 unit + 2 integration tests).
- **Docs:** `crates/insular-cli/docs/lsp.md` and `README.md` state that the server loads `insular.json` through the same validated config parser as check/build and reports malformed JSON, unknown keys, invalid alias names, non-string alias targets, and escaping paths as diagnostics naming the offending key.
- **Gate:** Full `./scripts/check.sh` serialized under `/tmp/insular-gate.lock` exited 0 (fmt, clippy workspace/server, tests, docs, machete, audit, coverage 100% lines/functions including `insular-lsp/src/diagnostics.rs` 100% lines/functions, CLI builds/checks, JS runtime/salt/e2e checks, example site check, scaffold smoke).
