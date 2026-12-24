+++
id = "insular-0118"
title = "Load LSP aliases through the validated config parser"
state = "idle"
created = "2026-12-24T15:43:02Z"
+++

GEN-03, GEN-06, GEN-09. crates/insular-lsp/src/diagnostics.rs:32-63: load_aliases reads insular.json with serde_json::from_str into serde_json::Value, returns an empty alias map on invalid JSON or non-object shapes, and silently skips non-string alias targets with continue. This reimplements config parsing and turns malformed config into a silent default. Conforming: reuse insular_core/insular site config parsing (or a shared boundary parser) and surface parse errors as LSP diagnostics or a typed error naming the bad key; absent file still yields no aliases. Verify with tests for invalid JSON, non-string alias value, and valid aliases; run cargo test -p insular-lsp.
