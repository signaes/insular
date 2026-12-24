+++
id = "insular-0126"
title = "Collect all manifest field errors in one pass"
state = "idle"
created = "2026-12-24T15:43:02Z"
+++

GEN-06. crates/insular-cli/src/package/manifest.rs:20-60, crates/insular-cli/src/add/manifest.rs:41-83, and crates/insular-core/src/template/analyze/manifest.rs:46-68 return on the first missing or wrong-typed field (name, version, dependencies, hash, files). A manifest with several problems reports only one. Conforming: validate all required fields and entries in one pass in stable order, collect every error with its field name, and return them together (shared with the single manifest parser). Verify with table tests for manifests missing/wrong-typing multiple fields and asserting all field names appear; run cargo test --workspace.
