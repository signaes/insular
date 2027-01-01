+++
id = "insular-0126"
title = "Collect all manifest field errors in one pass"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-24T15:43:02Z"
+++

GEN-06. crates/insular-cli/src/package/manifest.rs:20-60, crates/insular-cli/src/add/manifest.rs:41-83, and crates/insular-core/src/template/analyze/manifest.rs:46-68 return on the first missing or wrong-typed field (name, version, dependencies, hash, files). A manifest with several problems reports only one. Conforming: validate all required fields and entries in one pass in stable order, collect every error with its field name, and return them together (shared with the single manifest parser). Verify with table tests for manifests missing/wrong-typing multiple fields and asserting all field names appear; run cargo test --workspace.

## Done evidence

Collect all manifest field and entry errors in one pass

- Implementation: the shared CLI manifest parser (`crates/insular-cli/src/manifest/parse.rs`, used by `Manifest::parse` and `VersionManifest::parse` in `mod.rs`) now validates all fields and entries in one pass and returns every finding joined in stable order (`; `): root fields `name`, `version`, `dependencies`; version fields `name`, `version`, `hash`, `files`, `dependencies`; dependency entries by index; file entries in sorted key order. `crates/insular-core/src/template/analyze/manifest.rs` gained a pure `parse_manifest`, a `Findings(Vec<ManifestError>)` variant with `from_findings`, and collects both `name` and `version` findings in stable order before returning them together. Single-error display text is unchanged.
- Tests: added table tests in `crates/insular-cli/src/manifest/tests.rs` for root and version manifests with multiple missing/wrong-typed fields, multiple invalid dependency entries, multiple invalid file entries (including unsafe names plus wrong-typed hashes), asserting the exact stable-order message. Added core table tests in `crates/insular-core/src/template/analyze/tests/manifest.rs` for `parse_manifest`, non-object/invalid JSON, and `Findings` display/source, plus a multi-field analyzer diagnostic assertion in `tests/versioned.rs`. `cargo test --workspace` passed.
- Docs: documented one-pass manifest validation in `crates/insular-cli/docs/distribution.md` and added the contract row in `plan/contract.md` §9.15.
- Gate: full `./scripts/check.sh` serialized under `/tmp/insular-gate.lock` exited 0; coverage 100% lines (34034/0 missed) and 100% functions (3138/0 missed), including 100% lines/functions on the changed manifest modules; fmt, clippy (default/server/email), workspace tests, docs, machete, audit, CSS checks, JS package checks, Playwright e2e, example-site check, and scaffold check/build all passed.
- Decision: CLI manifest errors stay `CliError::Message` joined with `; ` (matching `ConfigError::Findings` display style) to preserve existing caller and message contracts; core uses a typed `Findings` variant so single findings retain their original variant.
