+++
id = "insular-0124"
title = "Collect all insular.json validation findings in one pass"
state = "idle"
created = "2026-12-24T15:43:02Z"
+++

GEN-06. crates/insular/src/runtime/config/parse.rs:62-64 returns only the first unknown top-level key, and parse_aliases at lines 160-172 returns on the first invalid alias; sections.rs and load.rs likewise return the first invalid field. Validation must collect every finding in stable order and report all of them, naming each key. Conforming: parse into a findings Vec in deterministic key order and return all errors (typed) after one pass; keep a single-error convenience only for non-validation callers if needed. Verify with a table test feeding a config with multiple unknown keys and invalid aliases/theme entries and asserting every finding is reported; run cargo test -p insular.
