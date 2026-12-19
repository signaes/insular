+++
id = "insular-0058"
title = "M1 Restore CLI JSON serialization error reporting"
state = "done"
owner = "fix-cli"
attempts = 1
created = "2026-12-19T09:32:29Z"
+++

Review finding M1. crates/insular-cli/src/output.rs now prints `serde_json::to_string(value).unwrap_or_default()` to stdout, emitting an empty line on serialization failure instead of reporting the error to stderr as before (GEN-06/TS-09 contract).

Tasks:
- Restore a fallible match that reports the serialization error to stderr (and/or returns the error per existing CLI contract) instead of printing empty JSON.
- Add a regression test for serialization failure output behavior if testable (table-driven where appropriate).
- Keep clippy/fmt/tests green.
