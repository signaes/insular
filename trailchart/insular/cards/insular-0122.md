+++
id = "insular-0122"
title = "Sort directory entries when converting colors"
state = "idle"
created = "2026-12-24T15:43:02Z"
+++

GEN-04. crates/insular-cli/src/convert_cmd/mod.rs:77-82: walk iterates std::fs::read_dir directly, so output lines and file write order depend on filesystem iteration order for directory inputs. Ordered output must be explicit. Conforming: collect entries, sort by path (or file name) with a stated tiebreaker, then recurse/write in sorted order. Verify with a test creating several files in a temp directory and asserting deterministic stdout order across runs; run cargo test -p insular-cli.
