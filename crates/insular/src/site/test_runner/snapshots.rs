use super::types::SnapshotStatus;
use super::*;

pub(super) fn missing_failure(
    entry: &crate::site::components::ComponentEntry,
    fixture: &Fixture,
    kind: &'static str,
) -> Failure {
    Failure {
        component: entry.name.clone(),
        fixture: fixture.name.clone(),
        kind,
        snapshot_path: snapshot_path_for(fixture, kind),
        outcome: SnapshotOutcome::Missing,
        message: format!(
            "missing {kind} snapshot for {} / {} (run with --update to create it)",
            entry.name, fixture.name
        ),
    }
}

pub(super) fn snapshot_path_for(fixture: &Fixture, kind: &'static str) -> PathBuf {
    match kind {
        "html" => fixture.html_snapshot_path.clone(),
        "js" => fixture.js_snapshot_path.clone(),
        "salt" => fixture.salt_snapshot_path.clone(),
        _ => fixture.html_snapshot_path.clone(),
    }
}

/// Compare `actual` against the snapshot at `path`.
///
/// Missing snapshots are created when `write_missing` is `true`. Stale
/// snapshots are overwritten only when `update` is `true`.
pub(super) fn check_snapshot(
    path: &Path,
    actual: &str,
    update: bool,
    write_missing: bool,
) -> SnapshotStatus {
    match std::fs::read_to_string(path) {
        Ok(expected) => {
            if expected == actual {
                SnapshotStatus::Matched
            } else if update {
                let _ = write_snapshot(path, actual);
                SnapshotStatus::Created
            } else {
                SnapshotStatus::Mismatch {
                    expected,
                    actual: actual.to_string(),
                }
            }
        }
        Err(_) => {
            if write_missing {
                let _ = write_snapshot(path, actual);
                SnapshotStatus::Created
            } else {
                SnapshotStatus::Missing
            }
        }
    }
}

/// Write a snapshot file, creating parent directories as needed.
fn write_snapshot(path: &Path, content: &str) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, content)
}
