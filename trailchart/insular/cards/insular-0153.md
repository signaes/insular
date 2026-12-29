+++
id = "insular-0153"
title = "Rust-only type and lint path for TSX components"
state = "idle"
created = "2026-12-29T20:45:28Z"
+++

Track the Cargo-only alternative to npm-distributed tooling: use tsrs_cli 7.1.0 (needs rustc 1.100) for type checking and an oxc_parser visitor for component-model lint rules (salt/bridge shapes, allowed props, no hooks in render). Compare diagnostics and UX with oxlint/tsrs npm wrappers.
