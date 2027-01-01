+++
id = "insular-0127"
title = "Report watcher setup failures in dev and gallery"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-24T15:43:02Z"
+++

GEN-02. crates/insular-cli/src/dev/watch.rs:64 and crates/insular-cli/src/gallery/watch.rs:40 ignore watcher.watch(&path, mode) with let _, so a watch registration failure (permissions, path race) silently leaves the dev server or gallery without live reload. Conforming: propagate/log the error with the path and exit or report a clear failure instead of continuing silently. Verify with a unit test using a fake watcher factory returning an error from watch and asserting the error is reported; run cargo test -p insular-cli --features server.

## Done evidence

Watcher start and path-registration failures now report the path and fail dev/gallery instead of continuing silently.

- Implementation: the dev watch loop lives in `crates/insular/src/dev/watch.rs` (the CLI `insular dev` consumes `insular::dev::watch` from `crates/insular-cli/src/dev/mod.rs`; there is no `crates/insular-cli/src/dev/watch.rs`). Added a narrow `PathWatcher` trait with a `NotifyWatcher` adapter so `watch_paths` returns `Result<(), DevError>` and maps each `watcher.watch` failure to `DevError::Watcher("failed to watch <path>: <error>")`, propagated by `watch_with` to the CLI which reports it and exits non-zero. In `crates/insular-cli/src/gallery/watch.rs`, `start_watcher` now returns a typed `WatchError` (`Start` / `Register { path, source }`), `GalleryWatcher::run` drives the event loop, and `run_async_with` reports the error naming the path and returns `ExitCode::FAILURE` before binding the port instead of serving without live reload.
- Tests: dev `watch_reports_initial_build_and_watcher_errors` uses fake watcher factories (`fail_watcher`, `failing_watch_watcher`, `closed_channel_watcher`) and asserts the watch registration error names `pages` and `watch boom`; gallery `start_watcher_reports_create_and_register_errors`, `run_async_reports_watcher_registration_failure`, and `watcher_run_finishes_when_channel_closes` assert typed reporting with the watched path and the failure exit path.
- Docs: `crates/insular-cli/docs/dev.md` documents watcher start/registration failure behavior for dev, gallery, and the embeddable API; `README.md` command list notes non-zero exit naming the path; `plan/contract.md` §9.8 adds the dev and gallery failure rows.
- Gate: full `./scripts/check.sh` serialized under `/tmp/insular-gate.lock` exit 0; coverage 100% lines (33942/0 missed) and 100% functions (3126/0 missed); `cargo test -p insular-cli --features server` passed (333 tests).
