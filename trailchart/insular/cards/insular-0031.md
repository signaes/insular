+++
id = "insular-0031"
title = "Replace remaining Result<T, String> outside insular-cli (RUST-03)"
state = "done"
owner = "rust-quality"
attempts = 1
created = "2026-12-18T17:47:27Z"
+++

Follow-up from insular-0004: typed CLI errors landed, but these production signatures still return `Result<_, String>`:

- crates/insular-core/src/template/analyze.rs: validate_tag_name, validate_bridge_value, read_manifest
- crates/insular/src/ts_compile.rs: compile_typescript_to_javascript
- crates/insular/src/site/css.rs: scope_css
- crates/insular/src/site/test_runner.rs: run, run_with_options, parse_fixture_spec
- crates/insular-macros/src/codegen.rs: codegen entry

Replace them with typed error enums (keeping context/source) and update callers/tests. Keep existing user-facing messages and do not add dependencies unless justified.

Acceptance: no production `Result<_, String>` remains in these crates and clippy/tests pass.
