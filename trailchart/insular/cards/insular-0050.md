+++
id = "insular-0050"
title = "Coverage: reach 100% lines/functions in insular-lsp (GEN-19 / RUST-15)"
state = "done"
owner = "coverage-small"
attempts = 1
created = "2026-12-18T19:36:28Z"
+++

Part of insular-0002. Current coverage: 73.95% lines (281/380), 63.64% functions (42/66), 74.92% regions. Remaining gap: 99 uncovered lines, 24 functions.

Add behavior-focused tests (GEN-07) and remove dead/unreachable paths (stable Rust rejects #[coverage(off)]); do not weaken tests. Verify `cargo llvm-cov -p insular-lsp --all-targets --fail-under-lines 100 --fail-under-functions 100` passes and `cargo test --workspace` stays green.
