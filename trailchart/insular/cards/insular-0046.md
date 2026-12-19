+++
id = "insular-0046"
title = "GEN-16/GEN-17 style sweep in insular"
state = "done"
owner = "style-insular"
attempts = 1
created = "2026-12-18T19:10:39Z"
+++

Part of insular-0012. Sweep non-test Rust code in crates/insular/src (and crates/insular/build.rs) for:
- GEN-16: blank line before if, match, loop or nested function blocks so setup reads on its own.
- GEN-17: long or compound conditions become named predicate/helper functions so the if reads as a sentence and the condition is directly testable.
Keep behavior byte-identical; tests unchanged and passing; run cargo fmt/clippy/test for insular.
Acceptance: no missing blank-line-before-block in non-test code; compound conditions extracted where appropriate.
