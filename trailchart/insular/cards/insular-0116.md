+++
id = "insular-0116"
title = "Propagate snapshot write failures in insular test"
state = "idle"
created = "2026-12-24T15:43:02Z"
+++

GEN-02. crates/insular/src/site/test_runner/snapshots.rs:46,57: check_snapshot ignores the Result of write_snapshot with let _, then reports SnapshotStatus::Created even when the snapshot file could not be written (permission denied, read-only tree, disk full). Errors are values and must not be swallowed. Conforming: check_snapshot returns a Result (or a Failed status carrying the io::Error) and run_with_options records a Failure/Error so insular test exits non-zero naming the path. Verify with a test pointing the snapshot directory at a read-only path or file blocker and asserting failure; run cargo test -p insular --features site.
