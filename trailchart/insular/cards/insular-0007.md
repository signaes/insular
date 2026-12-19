+++
id = "insular-0007"
title = "Move CLI clap surface out of main.rs (RUST-05)"
state = "done"
owner = "rust-cli-cleanup"
attempts = 1
created = "2026-12-18T17:00:38Z"
+++

RUST-05: src/main.rs parses and dispatches only; the clap surface belongs in src/cli.rs (or src/cli/args/<name>.rs when it grows).

crates/insular-cli/src/main.rs is 709 lines and holds `Cli`, `Command`, the subcommand enums and the full dispatch match.

Move the clap definitions into cli modules and leave main.rs to parse, dispatch and map the result to an exit code.

Acceptance: main.rs is a short parse/dispatch entry point and `insular --help` output is unchanged.
