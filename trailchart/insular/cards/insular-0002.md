+++
id = "insular-0002"
title = "Add llvm-cov coverage gate (RUST-15 / GEN-19)"
state = "done"
owner = "opencode"
attempts = 2
created = "2026-12-18T17:00:38Z"
+++

scripts/check.sh has no coverage gate.

Add `cargo llvm-cov --workspace --all-targets --fail-under-lines 100 --fail-under-functions 100` (GEN-19 floor is 99.8% lines), report regions alongside, and document every unreachable-line exclusion with a reason. Add tests or remove dead paths until the gate passes.

Acceptance: the check script runs the gate and passes; the measured numbers are recorded in the card reason.
