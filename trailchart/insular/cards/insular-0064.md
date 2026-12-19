+++
id = "insular-0064"
title = "L1 Fix macros entry test, safe_ident shape and setter dedupe"
state = "done"
owner = "fix-macros"
attempts = 1
created = "2026-12-19T09:32:29Z"
+++

Review low finding L1.
- crates/insular-macros/tests/entry.rs:5-7 is an assert-free compile-only test; point it at a real fixture component and assert generated builder methods (GEN-07).
- crates/insular-macros/src/codegen/util/naming.rs:20-30: safe_ident keyword escape fixed, but non-keyword/non-ident-shaped props (e.g. `2fa`, empty) still panic Ident::new_raw at expansion, violating invariant 5. Validate/escape shape first and add tests.
- Dedupe colliding generated setters in codegen/builder.rs:46-53.
Verify cargo fmt/clippy/test workspace green.
