+++
id = "insular-0052"
title = "Coverage: reach 100% lines/functions in insular-core (GEN-19 / RUST-15)"
state = "done"
owner = "coverage-core"
attempts = 1
created = "2026-12-18T19:36:28Z"
+++

Part of insular-0002. Current coverage: 81.19% lines (2891/3561), 87.43% functions (313/358), 78.84% regions. Remaining gap: 670 uncovered lines, 45 functions.

Add behavior-focused tests (GEN-07) and remove dead/unreachable paths (stable Rust rejects #[coverage(off)]); do not weaken tests. Verify `cargo llvm-cov -p insular-core --all-targets --fail-under-lines 100 --fail-under-functions 100` passes and `cargo test --workspace` stays green.
