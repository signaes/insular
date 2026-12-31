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

    let entries = collect_test_components(root)?;

    for (entry, template, state) in entries {
        let fixtures = discover_fixtures(root, &entry)?;

        for fixture in fixtures {
            let states: Vec<Option<Value>> = match &state {
                Some(list) => list.iter().cloned().map(Some).collect(),
                None => vec![None],
            };
            let mut rendered_html = String::new();

            for (index, state_value) in states.iter().enumerate() {
                let mut props = fixture.props.clone();

                if let Some(state) = state_value {
                    props
                        .entry("state".to_string())
                        .or_insert_with(|| state.clone());
                }
                let rendered = template.render(&props, &fixture.slots);

                if index == 0 {
                    rendered_html = rendered.clone();
                }
                let snapshot_fixture = if index == 0 {
                    fixture.clone()
                } else {
                    let mut variant = fixture.clone();
                    variant.html_snapshot_path =
                        variant_snapshot_path(&fixture.html_snapshot_path, index);
                    variant
                };

                match check_snapshot(
                    &snapshot_fixture.html_snapshot_path,
                    &rendered,
                    options.update,
                    write_missing,
                ) {
                    SnapshotStatus::Matched => {}
                    SnapshotStatus::Created => result.created.push(Created {
                        component: entry.name.clone(),
                        fixture: snapshot_fixture.name.clone(),
                        kind: "html",
                        snapshot_path: snapshot_fixture.html_snapshot_path.clone(),
                    }),
                    SnapshotStatus::Missing => {
                        result
                            .failures
                            .push(missing_failure(&entry, &snapshot_fixture, "html"));
                    }
                    SnapshotStatus::Mismatch { expected, actual } => {
                        result.failures.push(Failure {
                            component: entry.name.clone(),
                            fixture: snapshot_fixture.name.clone(),
                            kind: "html",
                            snapshot_path: snapshot_fixture.html_snapshot_path.clone(),
                            outcome: SnapshotOutcome::Mismatch { expected, actual },
                            message: format!(
                                "HTML snapshot mismatch for {} / {}",
                                entry.name, snapshot_fixture.name
                            ),
                        });
                    }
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

type TestComponent = (
    crate::site::components::ComponentEntry,
    Template,
    Option<Vec<Value>>,
);

fn collect_test_components(root: &Path) -> Result<Vec<TestComponent>, TestRunnerError> {
    let mut entries = Vec::new();

    for entry in crate::site::components::discover(root) {
        let template = match Template::parse_file(&entry.html_path) {
            Ok(template) => template,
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
        entries.push((entry, template, None));
    }

    if root.is_dir() {
        let site_root = test_site_root(root);
        let compiled =
            crate::site::tsx::compile_components_in_site(root, &site_root).map_err(|error| {
                TestRunnerError::TemplateParse {
                    path: root.to_path_buf(),
                    messages: error.to_string(),
                }
            })?;
        let mut aliases = insular_core::template::Aliases::new();
        for component in &compiled {
            aliases =
                aliases.with_precompiled(component.source.clone(), component.template.clone());
            if let Some(state) = &component.manifest.state {
                aliases = aliases.with_precompiled_state(
                    component.source.clone(),
                    state.initial.to_template_value(),
                );
            }
        }
        for component in compiled {
            let template =
                Template::parse_with_aliases(&component.template, &component.source, &aliases)
                    .map_err(|err| TestRunnerError::TemplateParse {
                        path: component.source.clone(),
                        messages: err
                            .diagnostics
                            .into_iter()
                            .map(|d| d.message)
                            .collect::<Vec<_>>()
                            .join("; "),
                    })?;
            let state = component.manifest.state.as_ref().map(|spec| {
                let initial = tsx_value_to_value(&spec.initial);
                let mut variants = vec![initial];
                for variant in &spec.variants {
                    let value = tsx_value_to_value(variant);
                    if !variants.contains(&value) {
                        variants.push(value);
                    }
                }
                variants
            });
            let entry = crate::site::components::ComponentEntry {
                name: component.manifest.name,
                html_path: component.source,
                css_path: None,
                script: None,
            };
            entries.push((entry, template, state));
        }
    }

    Ok(entries)
}

fn test_site_root(root: &Path) -> PathBuf {
    for ancestor in root.ancestors() {
        if ancestor.join("insular.json").is_file() {
            return ancestor.to_path_buf();
        }
    }
    root.to_path_buf()
}

fn variant_snapshot_path(base: &Path, index: usize) -> PathBuf {
    let name = base
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("snapshot.html");
    let variant_name = name.replace(".snapshot.html", &format!(".state-{index}.snapshot.html"));
    base.with_file_name(variant_name)
}

fn tsx_value_to_value(value: &crate::site::tsx::TsxValue) -> Value {
    match value {
        crate::site::tsx::TsxValue::Null => Value::Null,
        crate::site::tsx::TsxValue::Boolean(flag) => Value::Bool(*flag),
        crate::site::tsx::TsxValue::Number(number) => number
            .parse::<i64>()
            .map(Value::Int)
            .unwrap_or_else(|_| Value::Float(number.parse::<f64>().unwrap_or(0.0))),
        crate::site::tsx::TsxValue::String(text) => Value::Str(text.clone().into()),
        crate::site::tsx::TsxValue::Array(items) => {
            Value::List(items.iter().map(tsx_value_to_value).collect())
        }
        crate::site::tsx::TsxValue::Object(map) => Value::Map(
            map.iter()
                .map(|(key, item)| (key.clone(), tsx_value_to_value(item)))
                .collect(),
        ),
    }
}
