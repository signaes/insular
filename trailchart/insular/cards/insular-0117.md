+++
id = "insular-0117"
title = "Return a typed error from gallery asset loading"
state = "idle"
created = "2026-12-24T15:43:02Z"
+++

RUST-03. crates/insular-cli/src/gallery/assets.rs:13,20: read_asset and compile_or_read_js return Result<Vec<u8>, String>, breaking the typed CliError convention used by the rest of the CLI. Conforming: return Result<Vec<u8>, CliError> (or a small gallery error type with source) and format diagnostics from Display; keep asset problems collected as strings only at the gallery edge. Verify by compiling with the server feature and running cargo test -p insular-cli --features server.
