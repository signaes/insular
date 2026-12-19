+++
id = "insular-0054"
title = "Coverage: reach 100% lines/functions in insular (GEN-19 / RUST-15)"
state = "done"
owner = "coverage-insular"
attempts = 1
created = "2026-12-18T19:36:28Z"
+++

Part of insular-0002. Current coverage: 76.50% lines (5430/7098), 78.19% functions (527/674), 78.10% regions. Remaining gap: 1668 uncovered lines, 147 functions.

Add behavior-focused tests (GEN-07) and remove dead/unreachable paths (stable Rust rejects #[coverage(off)]); do not weaken tests. Verify `cargo llvm-cov -p insular --all-targets --fail-under-lines 100 --fail-under-functions 100` passes and `cargo test --workspace` stays green.
