+++
id = "insular-0122"
title = "Sort directory entries when converting colors"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-24T15:43:02Z"
+++

GEN-04. crates/insular-cli/src/convert_cmd/mod.rs:77-82: walk iterates std::fs::read_dir directly, so output lines and file write order depend on filesystem iteration order for directory inputs. Ordered output must be explicit. Conforming: collect entries, sort by path (or file name) with a stated tiebreaker, then recurse/write in sorted order. Verify with a test creating several files in a temp directory and asserting deterministic stdout order across runs; run cargo test -p insular-cli.

## Done evidence

Sort convert directory entries by file name with full-path tiebreaker; deterministic stdout/write order tested

- **Implementation:** `crates/insular-cli/src/convert_cmd/mod.rs` replaces direct `std::fs::read_dir` iteration in `walk` with `sorted_entry_paths`, which collects entry paths and sorts by `file_name()` with a full-path tiebreaker (`compare_entry_paths`) before recursing/writing, so stdout and write order are independent of filesystem iteration order (GEN-04).
- **Tests:** unit tests `compare_entry_paths_orders_by_file_name_then_full_path` and `sorted_entry_paths_orders_entries_by_file_name` in `crates/insular-cli/src/convert_cmd/tests.rs`; integration test `convert_directory_stdout_is_deterministic` in `crates/insular-cli/tests/cli.rs` builds a temp tree with several files and asserts byte-identical sorted stdout across two runs. `cargo test -p insular-cli` passed (328 unit + 9 CLI tests).
- **Docs:** `README.md` and `crates/insular-cli/docs/design-system.md` document sorted directory traversal with the tiebreaker.
- **Gate:** `./scripts/check.sh` serialized under `/tmp/insular-gate.lock` exited 0 (fmt, clippy workspace/server, workspace/server tests, docs, machete, audit, 100% line/function coverage with `convert_cmd/mod.rs` at 100% lines, CLI builds/checks, JS runtime/salt/e2e checks, example site check, scaffold smoke).
