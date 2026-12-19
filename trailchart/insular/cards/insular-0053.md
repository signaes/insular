+++
id = "insular-0053"
title = "Coverage: reach 100% lines/functions in insular-cli (GEN-19 / RUST-15)"
state = "done"
owner = "coverage-cli"
attempts = 1
created = "2026-12-18T19:36:28Z"
+++

Part of insular-0002. Current coverage: 60.21% lines (2730/4534), 58.84% functions (253/430), 58.82% regions. Remaining gap: 1804 uncovered lines, 177 functions. Largest uncovered files include cli/dispatch/component.rs, test_cmd.rs, convert_cmd/mod.rs, gallery/mod.rs, dev/watch.rs, status/report.rs, dev/handlers.rs.

Add behavior-focused tests (GEN-07) and remove dead/unreachable paths (stable Rust rejects #[coverage(off)]); do not weaken tests. Verify `cargo llvm-cov -p insular-cli --all-targets --features server --fail-under-lines 100 --fail-under-functions 100` (and default features as needed) passes and `cargo test --workspace` stays green.
