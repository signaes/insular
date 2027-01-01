+++
id = "insular-0124"
title = "Collect all insular.json validation findings in one pass"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-24T15:43:02Z"
+++

GEN-06. crates/insular/src/runtime/config/parse.rs:62-64 returns only the first unknown top-level key, and parse_aliases at lines 160-172 returns on the first invalid alias; sections.rs and load.rs likewise return the first invalid field. Validation must collect every finding in stable order and report all of them, naming each key. Conforming: parse into a findings Vec in deterministic key order and return all errors (typed) after one pass; keep a single-error convenience only for non-validation callers if needed. Verify with a table test feeding a config with multiple unknown keys and invalid aliases/theme entries and asserting every finding is reported; run cargo test -p insular.

## Done evidence

Collect every `insular.json` validation finding in one deterministic pass.

- Implementation: `crates/insular/src/runtime/config/error.rs` adds `ConfigError::Findings(Vec<ConfigError>)`, `ConfigError::findings()`, and a `from_findings` helper that keeps a single finding as its own typed variant; `Display` joins multiple findings with `; `. `parse.rs` walks the decoded JSON object in `BTreeMap` key order and collects every field finding, including all unknown top-level keys, every invalid alias key/value, and all nested `css`/`images`/`design` findings in key/index order. `sections.rs` validates every theme entry, image width/format, CSS token, and design field in one pass. `load.rs` resolves alias, theme, and design paths inside the same pass (through `parse_with_root`) so shape and path-resolution findings are reported together in top-level key order. Unknown keys inside `images`/`css`/`design` remain ignored as before. No new dependencies.
- Tests: table-driven tests in `crates/insular/src/runtime/config/tests/part_05.rs` cover multiple unknown keys, invalid aliases, invalid theme entries, and a combined config with 22 findings asserted in exact key order plus joined `Display` output; `load_collects_every_path_finding_in_deterministic_key_order` asserts path-resolution findings across aliases, theme, design, and mixed shape findings; single-finding variant preservation and ignored nested unknown keys are covered; `part_03.rs` covers `Findings` display. `cargo test -p insular` passed (all config tests and workspace tests in gate).
- Docs: `README.md`, `plan/cli.md` §7.2, `plan/contract.md` §9.8, and `crates/insular-cli/docs/build-pipeline.md` state that validation collects and reports every finding in deterministic key order, naming each key.
- Gate: full `./scripts/check.sh` serialized under `/tmp/insular-gate.lock` exit 0; coverage gate passed with 100% lines and 100% functions (`runtime/config/error.rs`, `load.rs`, `parse.rs`, `sections.rs` all 100% lines/functions).
