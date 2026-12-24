+++
id = "insular-0125"
title = "Share component manifest parsing and serialization"
state = "idle"
created = "2026-12-24T15:43:02Z"
+++

GEN-09. crates/insular-cli/src/package/manifest.rs:20 and crates/insular-cli/src/add/manifest.rs:41 duplicate parse_manifest, and package/manifest.rs:80-99 duplicates VersionManifest/to_json from add/lock.rs:103-148; the two copies already risk diverging in validation and escaping. Conforming: keep one manifest module/type for name/version/dependencies/hash/files and use it from package, add, and clone; encode with insular_core::json::encode rather than hand-built JSON. Verify by deleting the duplicate and running cargo test -p insular-cli plus the CLI integration tests.
