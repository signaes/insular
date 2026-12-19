+++
id = "insular-0049"
title = "Coverage: reach 100% lines/functions in insular-email (GEN-19 / RUST-15)"
state = "done"
owner = "coverage-small"
attempts = 1
created = "2026-12-18T19:36:28Z"
+++

Part of insular-0002. Current coverage: 73.70% lines (227/308), 67.35% functions (33/49), 76.21% regions. Remaining gap: 81 uncovered lines, 16 functions.

Add behavior-focused tests (GEN-07) and remove dead/unreachable paths (stable Rust rejects #[coverage(off)]); do not weaken tests. Verify `cargo llvm-cov -p insular-email --all-targets --fail-under-lines 100 --fail-under-functions 100` passes and `cargo test --workspace` stays green.
