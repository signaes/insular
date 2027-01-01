+++
id = "insular-0125"
title = "Share component manifest parsing and serialization"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-24T15:43:02Z"
+++

GEN-09. crates/insular-cli/src/package/manifest.rs:20 and crates/insular-cli/src/add/manifest.rs:41 duplicate parse_manifest, and package/manifest.rs:80-99 duplicates VersionManifest/to_json from add/lock.rs:103-148; the two copies already risk diverging in validation and escaping. Conforming: keep one manifest module/type for name/version/dependencies/hash/files and use it from package, add, and clone; encode with insular_core::json::encode rather than hand-built JSON. Verify by deleting the duplicate and running cargo test -p insular-cli plus the CLI integration tests.

## Done evidence

Unified component manifest parsing and serialization in one shared module.

- Implementation: added `crates/insular-cli/src/manifest/` (`mod.rs`, `parse.rs`, `encode.rs`) with `Manifest` (root: name/version/dependencies) and `VersionManifest` (adds hash/files), shared field parsers, safe relative file-name validation, and serialization through `insular_core::json::encode` with sorted keys and proper JSON escaping. Deleted duplicate `crates/insular-cli/src/package/manifest.rs` and `crates/insular-cli/src/add/manifest.rs`; `add/resolve.rs` now resolves manifests into the shared `VersionManifest`. `package`, `bump`, `add/install`, `add/lock`, `update/verify`, `update/target`, and `clone` all use the shared types; hand-built manifest JSON in package/add/bump is gone.
- Tests: moved and expanded parser/serializer coverage into `manifest/tests.rs` (root/version field errors, unsafe file names, deterministic key order, empty-dependency omission, round-trip, quotes/backslashes/newlines/control-character escaping); updated package/add tests and kept CLI integration tests green (`cargo test -p insular-cli --bin insular`: 328 passed; `cargo test -p insular-cli --test cli`: 8 passed).
- Docs/decisions: internal refactor with no format or CLI behavior change; no user docs or PLAN §11 decision update required. Card-level decision: root and version manifests are distinct types in one module so absent hash/files stay absent (GEN-01/GEN-03) while parsing/serialization is shared.
- Gate: full `./scripts/check.sh` serialized under `/tmp/insular-gate.lock` exit 0; coverage 100% lines (33833/0 missed) and 100% functions (3116/0 missed), including new manifest module; clippy/fmt/doc/machete/audit, server/email feature tests, JS checks, e2e, CSS, example-site and scaffold smoke all passed.
