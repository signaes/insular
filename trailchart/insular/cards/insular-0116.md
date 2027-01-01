+++
id = "insular-0116"
title = "Propagate snapshot write failures in insular test"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-24T15:43:02Z"
+++

GEN-02. crates/insular/src/site/test_runner/snapshots.rs:46,57: check_snapshot ignores the Result of write_snapshot with let _, then reports SnapshotStatus::Created even when the snapshot file could not be written (permission denied, read-only tree, disk full). Errors are values and must not be swallowed. Conforming: check_snapshot returns a Result (or a Failed status carrying the io::Error) and run_with_options records a Failure/Error so insular test exits non-zero naming the path. Verify with a test pointing the snapshot directory at a read-only path or file blocker and asserting failure; run cargo test -p insular --features site.

## Done evidence

Snapshot write failures propagate instead of being swallowed.

- Implementation: `check_snapshot` returns `Result<SnapshotStatus, SnapshotWriteError>` carrying the snapshot path and `io::Error`; stale-update and missing-write failures propagate instead of reporting `Created`. `run_with_options` records write failures as `Failure` with `SnapshotOutcome::Error` naming component/fixture and the path/error; a shared `record_snapshot_check` helper keeps HTML, JS view, and salt behavior aligned.
- Tests: `check_snapshot_propagates_write_errors_naming_path` (directory blocker on missing snapshot, read-only stale snapshot under update, error display/source), `run_reports_snapshot_write_failures_naming_path` (missing and `--update` stale write failures name the path), CLI `run_reports_snapshot_write_failure_as_nonzero` (text/JSON exit failure); existing creation/mismatch/verify behavior unchanged.
- Docs: README snapshot-testing section, `crates/insular-cli/docs/components.md`, `plan/contract.md` §9.14 row.
- Gate: full `./scripts/check.sh` serialized under `/tmp/insular-gate.lock` exit 0; coverage 100% lines (33230/0 missed) and 100% functions (3065/0 missed).
