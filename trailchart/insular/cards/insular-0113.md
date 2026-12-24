+++
id = "insular-0113"
title = "Reject overflowing numeric literals in the expression lexer"
state = "idle"
created = "2026-12-24T15:43:02Z"
+++

GEN-02, GEN-06. crates/insular-core/src/expr/lexer/scan.rs:72,74: read_number uses text.parse().unwrap_or(0.0) and unwrap_or(0), so an overflowing or unparsable numeric literal silently becomes 0 instead of a lex error; LexError::InvalidNumber exists but read_number returns () and never produces it. Conforming: read_number returns Result<(), LexError> and returns LexError::InvalidNumber at the literal start on parse failure, matching the JSON number parser. Verify with a unit test lexing a huge integer/float and asserting Err(LexError::InvalidNumber { .. }); run cargo test -p insular-core.
