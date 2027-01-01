use super::*;

/// One discovered test fixture.
#[derive(Debug, Clone)]
pub struct Fixture {
    /// File stem of the fixture, e.g. `default` or `primary`.
    pub name: String,

    /// Absolute path to the `.test.json` file.
    pub test_path: PathBuf,

    /// Absolute path to the expected HTML snapshot.
    pub html_snapshot_path: PathBuf,

    /// Absolute path to the expected JS view snapshot.
    pub js_snapshot_path: PathBuf,

    /// Absolute path to the expected salt bundle snapshot.
    pub salt_snapshot_path: PathBuf,

    /// Props to pass to the component.
    pub props: Props,

    /// Slot contents to pass to the component, parsed as HTML fragments.
    pub slots: Slots,

    /// Whether to generate and compare a JS view snapshot.
    pub js: bool,
}

/// The outcome of comparing one snapshot.
#[derive(Debug, Clone, PartialEq)]
pub enum SnapshotOutcome {
    /// Snapshot matched the actual output.
    Match,

    /// Snapshot file is missing.
    Missing,

    /// Snapshot file exists but differs from actual output.
    Mismatch {
        /// Expected content read from the snapshot file.
        expected: String,
        /// Actual content produced by the render path.
        actual: String,
    },

    /// The render path or snapshot write failed (e.g. JS view codegen
    /// unsupported feature, unreadable/unwritable snapshot path).
    Error,
}

/// A single failing snapshot assertion.
#[derive(Debug, Clone)]
pub struct Failure {
    /// Component name (tag stem).
    pub component: String,

    /// Fixture name.
    pub fixture: String,

    /// Kind of snapshot that failed: `html`, `js`, or `salt`.
    pub kind: &'static str,

    /// Absolute path to the snapshot file.
    pub snapshot_path: PathBuf,

    /// What went wrong.
    pub outcome: SnapshotOutcome,

    /// Human-readable message describing the failure.
    pub message: String,
}

/// A snapshot that was created during the run.
#[derive(Debug, Clone)]
pub struct Created {
    /// Component name (tag stem).
    pub component: String,

    /// Fixture name.
    pub fixture: String,

    /// Kind of snapshot that was created: `html`, `js`, or `salt`.
    pub kind: &'static str,

    /// Absolute path to the snapshot file.
    pub snapshot_path: PathBuf,
}

/// Result of running the snapshot test suite.
#[derive(Debug, Clone)]
pub struct RunResult {
    /// Snapshots that were created because they were missing.
    pub created: Vec<Created>,

    /// Snapshots that failed to match or failed to render.
    pub failures: Vec<Failure>,
}

/// Options controlling how snapshot tests are run.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct RunOptions {
    /// Overwrite stale snapshots with the current output.
    pub update: bool,

    /// Fail on missing snapshots instead of creating them.
    pub verify: bool,
}

/// Internal status returned by `check_snapshot`.
#[derive(Debug)]
pub(super) enum SnapshotStatus {
    /// Snapshot already existed and matched the actual output.
    Matched,

    /// Snapshot did not exist or was stale and has been written.
    Created,

    /// Snapshot exists but differs from the actual output.
    Mismatch {
        /// Expected content read from the snapshot file.
        expected: String,
        /// Actual content produced by the render path.
        actual: String,
    },

    /// Snapshot is missing and was not written.
    Missing,
}
