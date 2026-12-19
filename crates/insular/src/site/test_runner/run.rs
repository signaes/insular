use super::snapshots::{check_snapshot, missing_failure};
use super::types::SnapshotStatus;
use super::*;

/// Run snapshot tests for every component under `root`.
///
/// Missing snapshots are created from the current output and reported in
/// `created`. When `update` is `true`, stale snapshots are also overwritten.
pub fn run(root: &Path, update: bool) -> Result<RunResult, TestRunnerError> {
    run_with_options(
        root,
        &RunOptions {
            update,
            verify: false,
        },
    )
}

/// Run snapshot tests with explicit options.
///
/// When `verify` is `true`, missing snapshots are reported as failures instead
/// of being written.
pub fn run_with_options(root: &Path, options: &RunOptions) -> Result<RunResult, TestRunnerError> {
    let mut result = RunResult {
        created: Vec::new(),
        failures: Vec::new(),
    };
    let write_missing = !options.verify;

    for entry in crate::site::components::discover(root) {
        let fixtures = discover_fixtures(root, &entry)?;

        let template = match Template::parse_file(&entry.html_path) {
            Ok(t) => t,
            Err(err) => {
                return Err(TestRunnerError::TemplateParse {
                    path: entry.html_path.clone(),
                    messages: err
                        .diagnostics
                        .into_iter()
                        .map(|d| d.message)
                        .collect::<Vec<_>>()
                        .join("; "),
                });
            }
        };

        for fixture in fixtures {
            let rendered_html = template.render(&fixture.props, &fixture.slots);

            match check_snapshot(
                &fixture.html_snapshot_path,
                &rendered_html,
                options.update,
                write_missing,
            ) {
                SnapshotStatus::Matched => {}
                SnapshotStatus::Created => result.created.push(Created {
                    component: entry.name.clone(),
                    fixture: fixture.name.clone(),
                    kind: "html",
                    snapshot_path: fixture.html_snapshot_path.clone(),
                }),
                SnapshotStatus::Missing => {
                    result
                        .failures
                        .push(missing_failure(&entry, &fixture, "html"));
                }
                SnapshotStatus::Mismatch { expected, actual } => {
                    result.failures.push(Failure {
                        component: entry.name.clone(),
                        fixture: fixture.name.clone(),
                        kind: "html",
                        snapshot_path: fixture.html_snapshot_path.clone(),
                        outcome: SnapshotOutcome::Mismatch { expected, actual },
                        message: format!(
                            "HTML snapshot mismatch for {} / {}",
                            entry.name, fixture.name
                        ),
                    });
                }
            }

            // JS view snapshots are generated only when the fixture opts in.
            if fixture.js {
                match crate::site::js_view_codegen::generate_view(template.analyzed()) {
                    Ok(js) => match check_snapshot(
                        &fixture.js_snapshot_path,
                        &js,
                        options.update,
                        write_missing,
                    ) {
                        SnapshotStatus::Matched => {}
                        SnapshotStatus::Created => result.created.push(Created {
                            component: entry.name.clone(),
                            fixture: fixture.name.clone(),
                            kind: "js",
                            snapshot_path: fixture.js_snapshot_path.clone(),
                        }),
                        SnapshotStatus::Missing => {
                            result
                                .failures
                                .push(missing_failure(&entry, &fixture, "js"));
                        }
                        SnapshotStatus::Mismatch { expected, actual } => {
                            result.failures.push(Failure {
                                component: entry.name.clone(),
                                fixture: fixture.name.clone(),
                                kind: "js",
                                snapshot_path: fixture.js_snapshot_path.clone(),
                                outcome: SnapshotOutcome::Mismatch { expected, actual },
                                message: format!(
                                    "JS view snapshot mismatch for {} / {}",
                                    entry.name, fixture.name
                                ),
                            });
                        }
                    },
                    Err(err) => {
                        result.failures.push(Failure {
                            component: entry.name.clone(),
                            fixture: fixture.name.clone(),
                            kind: "js",
                            snapshot_path: fixture.js_snapshot_path.clone(),
                            outcome: SnapshotOutcome::Error,
                            message: format!(
                                "JS view codegen failed for {} / {}: {}",
                                entry.name, fixture.name, err
                            ),
                        });
                    }
                }
            }

            // Salt bundle snapshots are generated whenever the rendered HTML
            // contains salt bindings. This catches regressions in the bundle
            // that the build emits for client-side interactivity.
            let salt_usage = crate::site::salt_assets::collect_usage(&rendered_html);

            if !salt_usage.is_empty() {
                let bundle = crate::site::salt_assets::generate_bundle(&salt_usage);

                match check_snapshot(
                    &fixture.salt_snapshot_path,
                    &bundle,
                    options.update,
                    write_missing,
                ) {
                    SnapshotStatus::Matched => {}
                    SnapshotStatus::Created => result.created.push(Created {
                        component: entry.name.clone(),
                        fixture: fixture.name.clone(),
                        kind: "salt",
                        snapshot_path: fixture.salt_snapshot_path.clone(),
                    }),
                    SnapshotStatus::Missing => {
                        result
                            .failures
                            .push(missing_failure(&entry, &fixture, "salt"));
                    }
                    SnapshotStatus::Mismatch { expected, actual } => {
                        result.failures.push(Failure {
                            component: entry.name.clone(),
                            fixture: fixture.name.clone(),
                            kind: "salt",
                            snapshot_path: fixture.salt_snapshot_path.clone(),
                            outcome: SnapshotOutcome::Mismatch { expected, actual },
                            message: format!(
                                "Salt bundle snapshot mismatch for {} / {}",
                                entry.name, fixture.name
                            ),
                        });
                    }
                }
            }
        }
    }

    Ok(result)
}
