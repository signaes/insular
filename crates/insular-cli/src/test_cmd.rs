//! The `insular test` command.
//!
//! Discovers components, renders each test fixture through the interpreter,
//! generates the JS view, and compares both against committed snapshot files.
//! Missing snapshots are created automatically; use `--update` to overwrite
//! existing stale snapshots.

use std::path::Path;
use std::process::ExitCode;

use insular::site::test_runner::{Created, Failure, SnapshotOutcome};

/// Run `insular test` against a components directory.
pub fn run(dir: &Path, update: bool) -> ExitCode {
    let result = match insular::site::test_runner::run(dir, update) {
        Ok(result) => result,
        Err(err) => {
            eprintln!("error: {err}");
            return ExitCode::FAILURE;
        }
    };

    for created in &result.created {
        print_created(created);
    }

    if result.failures.is_empty() {
        if result.created.is_empty() {
            println!("All snapshots matched.");
        } else {
            let count = result.created.len();
            println!(
                "All snapshots matched. Created {count} snapshot{}.",
                plural(count)
            );
        }
        return ExitCode::SUCCESS;
    }

    for failure in &result.failures {
        print_failure(failure);
    }

    let count = result.failures.len();
    eprintln!("\nerror: {count} snapshot failure{}", plural(count));
    ExitCode::FAILURE
}

fn print_created(created: &Created) {
    let path = created.snapshot_path.display();
    println!(
        "created snapshot for {} / {} ({}): {}",
        created.component, created.fixture, created.kind, path
    );
}

fn print_failure(failure: &Failure) {
    let path = failure.snapshot_path.display();
    match &failure.outcome {
        SnapshotOutcome::Match => {}
        SnapshotOutcome::Missing => {
            eprintln!(
                "error: missing snapshot for {} / {} ({}): {}",
                failure.component, failure.fixture, failure.kind, path
            );
            eprintln!("   | run with --update to create it");
        }
        SnapshotOutcome::Mismatch { expected, actual } => {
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
        SnapshotOutcome::Error => {
            eprintln!(
                "error: {} / {} ({}): {}",
                failure.component, failure.fixture, failure.kind, failure.message
            );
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
