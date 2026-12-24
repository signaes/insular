+++
id = "insular-0127"
title = "Report watcher setup failures in dev and gallery"
state = "idle"
created = "2026-12-24T15:43:02Z"
+++

GEN-02. crates/insular-cli/src/dev/watch.rs:64 and crates/insular-cli/src/gallery/watch.rs:40 ignore watcher.watch(&path, mode) with let _, so a watch registration failure (permissions, path race) silently leaves the dev server or gallery without live reload. Conforming: propagate/log the error with the path and exit or report a clear failure instead of continuing silently. Verify with a unit test using a fake watcher factory returning an error from watch and asserting the error is reported; run cargo test -p insular-cli --features server.
