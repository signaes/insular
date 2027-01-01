//! The `insular test` command.
//!
//! Discovers components, renders each test fixture through the interpreter,
//! generates the JS view, and compares both against committed snapshot files.
//! Missing snapshots are created automatically; use `--update` to overwrite
//! existing stale snapshots.

use std::path::Path;
use std::process::ExitCode;

use insular::site::test_runner::{Created, Failure, RunOptions, RunResult, SnapshotOutcome};
use serde::Serialize;

use crate::output::Output;

/// Structured output for `insular test`.
#[derive(Serialize)]
struct TestResult {
    ok: bool,
    created: Vec<TestCreated>,
    failures: Vec<TestFailure>,
}

#[derive(Serialize)]
struct TestCreated {
    component: String,
    fixture: String,
    kind: String,
    path: String,
}

#[derive(Serialize)]
struct TestFailure {
    component: String,
    fixture: String,
    kind: String,
    path: String,
    outcome: String,
    message: String,
}

/// Run `insular test` against a components directory.
pub fn run(dir: &Path, update: bool, verify: bool, out: Output) -> ExitCode {
    let options = RunOptions { update, verify };
    let result = match insular::site::test_runner::run_with_options(dir, &options) {
        Ok(result) => result,
        Err(err) => {
            out.error(&err.to_string());
            return ExitCode::FAILURE;
        }
    };

    for created in &result.created {
        print_created(created, out);
    }

    if result.failures.is_empty() {
        let count = result.created.len();
        out.print(&success_message(count), &to_test_result(&result));
        return ExitCode::SUCCESS;
    }

    for failure in &result.failures {
        print_failure(failure, out);
    }

    let count = result.failures.len();
    out.error(&format!("{count} snapshot failure{}", plural(count)));
    out.print("", &to_test_result(&result));
    ExitCode::FAILURE
}

fn success_message(count: usize) -> String {
    if count == 0 {
        "All snapshots matched.".to_string()
    } else {
        format!(
            "All snapshots matched. Created {count} snapshot{}.",
            plural(count)
        )
    }
}

fn to_test_result(result: &RunResult) -> TestResult {
    TestResult {
        ok: result.failures.is_empty(),
        created: result
            .created
            .iter()
            .map(|c| TestCreated {
                component: c.component.clone(),
                fixture: c.fixture.clone(),
                kind: c.kind.to_string(),
                path: c.snapshot_path.display().to_string(),
            })
            .collect(),
        failures: result
            .failures
            .iter()
            .map(|f| TestFailure {
                component: f.component.clone(),
                fixture: f.fixture.clone(),
                kind: f.kind.to_string(),
                path: f.snapshot_path.display().to_string(),
                outcome: outcome_name(&f.outcome).to_string(),
                message: f.message.clone(),
            })
            .collect(),
    }
}

fn outcome_name(outcome: &SnapshotOutcome) -> &'static str {
    match outcome {
        SnapshotOutcome::Match => "match",
        SnapshotOutcome::Missing => "missing",
        SnapshotOutcome::Mismatch { .. } => "mismatch",
        SnapshotOutcome::Error => "error",
    }
}

fn print_created(created: &Created, out: Output) {
    let path = created.snapshot_path.display();
    out.print_text(&format!(
        "created snapshot for {} / {} ({}): {}",
        created.component, created.fixture, created.kind, path
    ));
}

fn print_failure(failure: &Failure, out: Output) {
    let path = failure.snapshot_path.display();

    match &failure.outcome {
        SnapshotOutcome::Match => {}
        SnapshotOutcome::Missing => {
            if matches!(out, Output::Text) {
                eprintln!(
                    "error: missing snapshot for {} / {} ({}): {}",
                    failure.component, failure.fixture, failure.kind, path
                );
                eprintln!("   | run with --update to create it");
            }
        }
        SnapshotOutcome::Mismatch { expected, actual } => {
            if matches!(out, Output::Text) {
                eprintln!(
                    "error: snapshot mismatch for {} / {} ({}): {}",
                    failure.component, failure.fixture, failure.kind, path
                );
                print_mismatch_lines(expected, actual);
            }
        }
        SnapshotOutcome::Error => {
            if matches!(out, Output::Text) {
                eprintln!(
                    "error: {} / {} ({}): {}",
                    failure.component, failure.fixture, failure.kind, failure.message
                );
            }
        }
    }
}

fn print_mismatch_lines(expected: &str, actual: &str) {
    eprintln!("   |");

    for line in diff_lines(expected, actual) {
        eprintln!("   | {line}");
    }
    eprintln!("   |");
}

fn diff_lines(expected: &str, actual: &str) -> Vec<String> {
    let expected_lines: Vec<&str> = expected.lines().collect();
    let actual_lines: Vec<&str> = actual.lines().collect();
    let mut out = Vec::new();
    let max_len = expected_lines.len().max(actual_lines.len());

    for i in 0..max_len {
        let e = expected_lines.get(i).unwrap_or(&"");
        let a = actual_lines.get(i).unwrap_or(&"");

        if e == a {
            out.push(format!("  {e}"));
        } else {
            out.push(format!("- {e}"));
            out.push(format!("+ {a}"));
        }
    }
    out
}

fn plural(n: usize) -> &'static str {
    if n == 1 { "" } else { "s" }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)] // Tests fail fast by panicking; production paths deny both lints.
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_dir(name: &str) -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!(
            "insular-test-cmd-{name}-{}-{n}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn write_file(path: &Path, content: &str) {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(path, content).unwrap();
    }

    fn component_dir(name: &str, fixture: &str) -> PathBuf {
        let dir = temp_dir(name);
        write_file(&dir.join("button/button.html"), "<button>Hi</button>");
        write_file(&dir.join("button/tests/default.test.json"), fixture);
        dir
    }

    fn failure(outcome: SnapshotOutcome) -> Failure {
        Failure {
            component: "button".to_string(),
            fixture: "default".to_string(),
            kind: "html",
            snapshot_path: PathBuf::from("/tmp/snapshot.html"),
            outcome,
            message: "boom".to_string(),
        }
    }

    #[test]
    fn run_creates_matches_and_updates_snapshots() {
        let dir = component_dir("flow", r#"{"props":{},"js":false}"#);

        assert_eq!(run(&dir, false, false, Output::Text), ExitCode::SUCCESS);
        assert!(dir.join("button/tests/default.snapshot.html").is_file());
        assert_eq!(run(&dir, false, false, Output::Json), ExitCode::SUCCESS);

        write_file(&dir.join("button/tests/default.snapshot.html"), "stale\n");
        assert_eq!(run(&dir, false, false, Output::Text), ExitCode::FAILURE);
        assert_eq!(run(&dir, false, false, Output::Json), ExitCode::FAILURE);
        assert_eq!(run(&dir, true, false, Output::Text), ExitCode::SUCCESS);
        assert_eq!(run(&dir, false, false, Output::Text), ExitCode::SUCCESS);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn run_verify_reports_missing_snapshot() {
        let dir = component_dir("verify", r#"{"props":{},"js":false}"#);
        assert_eq!(run(&dir, false, true, Output::Text), ExitCode::FAILURE);
        assert_eq!(run(&dir, false, true, Output::Json), ExitCode::FAILURE);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn run_reports_runner_errors() {
        let dir = component_dir("error", "{not json");
        assert_eq!(run(&dir, false, false, Output::Text), ExitCode::FAILURE);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn run_reports_snapshot_write_failure_as_nonzero() {
        let dir = component_dir("blocked", r#"{"props":{},"js":false}"#);
        let blocked = dir.join("button/tests/default.snapshot.html");
        std::fs::create_dir_all(&blocked).unwrap();

        assert_eq!(run(&dir, false, false, Output::Text), ExitCode::FAILURE);
        assert_eq!(run(&dir, false, false, Output::Json), ExitCode::FAILURE);
        assert!(blocked.is_dir());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn formatting_helpers_cover_all_outcomes_and_pluralization() {
        assert_eq!(plural(0), "s");
        assert_eq!(plural(1), "");
        assert_eq!(plural(2), "s");
        assert_eq!(success_message(0), "All snapshots matched.");
        assert_eq!(
            success_message(1),
            "All snapshots matched. Created 1 snapshot."
        );
        assert_eq!(
            success_message(2),
            "All snapshots matched. Created 2 snapshots."
        );

        assert_eq!(outcome_name(&SnapshotOutcome::Match), "match");
        assert_eq!(outcome_name(&SnapshotOutcome::Missing), "missing");
        assert_eq!(
            outcome_name(&SnapshotOutcome::Mismatch {
                expected: String::new(),
                actual: String::new(),
            }),
            "mismatch"
        );
        assert_eq!(outcome_name(&SnapshotOutcome::Error), "error");

        let created = Created {
            component: "button".to_string(),
            fixture: "default".to_string(),
            kind: "html",
            snapshot_path: PathBuf::from("/tmp/snapshot.html"),
        };
        print_created(&created, Output::Text);
        print_created(&created, Output::Json);

        let result = RunResult {
            created: vec![created],
            failures: vec![
                failure(SnapshotOutcome::Match),
                failure(SnapshotOutcome::Missing),
                failure(SnapshotOutcome::Mismatch {
                    expected: "same\nleft".to_string(),
                    actual: "same\nright\nextra".to_string(),
                }),
                failure(SnapshotOutcome::Error),
            ],
        };
        let converted = to_test_result(&result);
        assert!(!converted.ok);
        assert_eq!(converted.created.len(), 1);
        assert_eq!(converted.failures.len(), 4);
        assert_eq!(converted.failures[2].outcome, "mismatch");
        assert_eq!(converted.failures[3].outcome, "error");

        for outcome in [
            SnapshotOutcome::Match,
            SnapshotOutcome::Missing,
            SnapshotOutcome::Mismatch {
                expected: "same\nleft".to_string(),
                actual: "same\nright\nextra".to_string(),
            },
            SnapshotOutcome::Error,
        ] {
            print_failure(&failure(outcome.clone()), Output::Text);
            print_failure(&failure(outcome), Output::Json);
        }
        print_mismatch_lines("a\nb", "a\nc\nd");
        assert_eq!(diff_lines("a", "a"), vec!["  a".to_string()]);
        assert_eq!(
            diff_lines("a", "b"),
            vec!["- a".to_string(), "+ b".to_string()]
        );
    }
}
