+++
id = "insular-0113"
title = "Reject overflowing numeric literals in the expression lexer"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-24T15:43:02Z"
+++

GEN-02, GEN-06. crates/insular-core/src/expr/lexer/scan.rs:72,74: read_number uses text.parse().unwrap_or(0.0) and unwrap_or(0), so an overflowing or unparsable numeric literal silently becomes 0 instead of a lex error; LexError::InvalidNumber exists but read_number returns () and never produces it. Conforming: read_number returns Result<(), LexError> and returns LexError::InvalidNumber at the literal start on parse failure, matching the JSON number parser. Verify with a unit test lexing a huge integer/float and asserting Err(LexError::InvalidNumber { .. }); run cargo test -p insular-core.

## Done evidence

Expression lexer rejects overflowing numbers with InvalidNumber

- Implementation: `crates/insular-core/src/expr/lexer/scan.rs` `read_number` now returns `Result<(), LexError>`; `parse_integer` rejects literals outside `i64`, `parse_float` rejects unparsable or non-finite (`inf`) literals, both returning `LexError::InvalidNumber { position: literal_start }`; `crates/insular-core/src/expr/lexer/mod.rs` propagates with `?`.
- Tests: table-driven lexer boundary/overflow tests (`lexes_numbers_at_integer_and_float_boundaries`, `rejects_overflowing_numeric_literals`) cover scalar boundaries, 400-digit integer, 400-digit float overflow, 1e309 overflow, and nonzero literal offset; parser test `rejects_overflowing_numeric_literal_as_lex_error` covers `ExprError::Lex` propagation.
- Docs: `plan/authoring-format.md`, `README.md`, and `crates/insular-cli/docs/components.md` document `i64`/finite `f64` literal bounds and lex errors.
- Gate: full `./scripts/check.sh` under shared lock exit 0; coverage `insular-core/src/expr/lexer/scan.rs` 100% lines / 100% functions; `cargo test -p insular-core` 366 passed.
