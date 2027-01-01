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

/// Error returned when a snapshot file cannot be written to disk.
#[derive(Debug)]
pub(super) struct SnapshotWriteError {
    path: PathBuf,
    source: std::io::Error,
}

impl SnapshotWriteError {
    fn new(path: &Path, source: std::io::Error) -> Self {
        Self {
            path: path.to_path_buf(),
            source,
        }
    }
}

impl std::fmt::Display for SnapshotWriteError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "cannot write snapshot {}: {}",
            self.path.display(),
            self.source
        )
    }
}

impl std::error::Error for SnapshotWriteError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.source)
    }
}

/// Compare `actual` against the snapshot at `path`.
///
/// Missing snapshots are created when `write_missing` is `true`. Stale
/// snapshots are overwritten only when `update` is `true`. Write failures are
/// returned with the snapshot path instead of being reported as created.
pub(super) fn check_snapshot(
    path: &Path,
    actual: &str,
    update: bool,
    write_missing: bool,
) -> Result<SnapshotStatus, SnapshotWriteError> {
    match std::fs::read_to_string(path) {
        Ok(expected) => {
            if expected == actual {
                Ok(SnapshotStatus::Matched)
            } else if update {
                write_and_report(path, actual)
            } else {
                Ok(SnapshotStatus::Mismatch {
                    expected,
                    actual: actual.to_string(),
                })
            }
        }
        Err(_) => {
            if write_missing {
                write_and_report(path, actual)
            } else {
                Ok(SnapshotStatus::Missing)
            }
        }
    }
}

fn write_and_report(path: &Path, actual: &str) -> Result<SnapshotStatus, SnapshotWriteError> {
    write_snapshot(path, actual)
        .map(|()| SnapshotStatus::Created)
        .map_err(|source| SnapshotWriteError::new(path, source))
}

/// Write a snapshot file, creating parent directories as needed.
fn write_snapshot(path: &Path, content: &str) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, content)
}
