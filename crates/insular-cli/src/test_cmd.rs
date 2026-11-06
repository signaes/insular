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
            out.error(&err);
            return ExitCode::FAILURE;
        }
    };

    for created in &result.created {
        print_created(created, out);
    }

    if result.failures.is_empty() {
        let count = result.created.len();
        out.print(
            &if count == 0 {
                "All snapshots matched.".to_string()
            } else {
                format!(
                    "All snapshots matched. Created {count} snapshot{}.",
                    plural(count)
                )
            },
            &to_test_result(&result),
        );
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
                eprintln!("   |");
                for line in diff_lines(expected, actual) {
                    eprintln!("   | {line}");
                }
                eprintln!("   |");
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
