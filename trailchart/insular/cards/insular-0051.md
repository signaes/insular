+++
id = "insular-0051"
title = "Coverage: reach 100% lines/functions in insular-macros (GEN-19 / RUST-15)"
state = "done"
owner = "coverage-small"
attempts = 1
created = "2026-12-18T19:36:28Z"
+++

Part of insular-0002. Current coverage: 73.19% lines (748/1022), 73.33% functions (88/120), 70.82% regions. Remaining gap: 274 uncovered lines, 32 functions.

Add behavior-focused tests (GEN-07) and remove dead/unreachable paths (stable Rust rejects #[coverage(off)]); do not weaken tests. Verify `cargo llvm-cov -p insular-macros --all-targets --fail-under-lines 100 --fail-under-functions 100` passes and `cargo test --workspace` stays green.
