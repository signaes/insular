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
    let mut prepared = Vec::with_capacity(entries.len());
    let mut findings = Vec::new();

    for (entry, template, state) in entries {
        let fixtures = discover_fixtures(root, &entry)?;
        validate_component_fixtures(&entry, &fixtures, &mut findings);
        prepared.push((entry, template, state, fixtures));
    }

    if !findings.is_empty() {
        return Err(TestRunnerError::PropValidation { findings });
    }

    for (entry, template, state, fixtures) in prepared {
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

    if !root.is_dir() {
        return Ok(entries);
    }

    let site_root = test_site_root(root);
    let compiled =
        crate::site::tsx::compile_components_in_site(root, &site_root).map_err(|error| {
            TestRunnerError::TemplateParse {
                path: root.to_path_buf(),
                messages: error.to_string(),
            }
        })?;
    let content_root = site_root.join("content");
    let mut aliases = insular_core::template::Aliases::new()
        .with_components_root(root.to_path_buf())
        .with_content_root(content_root.clone());
    for component in &compiled {
        aliases = aliases.with_precompiled(component.source.clone(), component.template.clone());
        if let Some(state) = &component.manifest.state {
            aliases = aliases.with_precompiled_state(
                component.source.clone(),
                state.initial.to_template_value(),
            );
        }
    }
    let (aliases, _) =
        crate::site::mdx::precompile_components(root, aliases, &root.join(".insular"));
    let (aliases, _) =
        crate::site::mdx::precompile_components(&content_root, aliases, &root.join(".insular"));
    let (aliases, _) = crate::site::types_sidecar::load_sidecars(root, root, aliases);

    for entry in crate::site::components::discover(root) {
        let template = Template::parse_file_with_aliases(&entry.html_path, &aliases)?;
        entries.push((entry, template, None));
    }

    {
        let mut taken: std::collections::BTreeSet<String> = entries
            .iter()
            .map(|(entry, _, _)| entry.name.clone())
            .collect();
        for (name, path) in discover_markdown_component_paths(root) {
            if !taken.insert(name.clone()) {
                continue;
            }
            let source =
                std::fs::read_to_string(&path).map_err(|error| TestRunnerError::TemplateParse {
                    path: path.clone(),
                    messages: error.to_string(),
                })?;
            let lowered = crate::site::mdx::lower_component_with_roots(
                &source,
                &path,
                aliases.components_root(),
                aliases.content_root(),
            )
            .map_err(|error| TestRunnerError::TemplateParse {
                path: path.clone(),
                messages: error
                    .diagnostics
                    .into_iter()
                    .map(|d| d.message)
                    .collect::<Vec<_>>()
                    .join("; "),
            })?;
            let template =
                Template::parse_with_aliases(&lowered, &path, &aliases).map_err(|err| {
                    TestRunnerError::TemplateParse {
                        path: path.clone(),
                        messages: err
                            .diagnostics
                            .into_iter()
                            .map(|d| d.message)
                            .collect::<Vec<_>>()
                            .join("; "),
                    }
                })?;
            let entry = crate::site::components::ComponentEntry {
                name,
                html_path: path,
                css_path: None,
                script: None,
            };
            entries.push((entry, template, None));
        }
        for component in compiled {
            let template =
                Template::parse_with_aliases(&component.template, &component.source, &aliases)?;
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

fn validate_component_fixtures(
    entry: &crate::site::components::ComponentEntry,
    fixtures: &[Fixture],
    findings: &mut Vec<String>,
) {
    let extension = entry.html_path.extension().and_then(|ext| ext.to_str());

    if !matches!(extension, Some("html" | "svg")) {
        return;
    }

    let sidecar = crate::site::types_sidecar::sidecar_path(&entry.html_path);

    if !sidecar.is_file() {
        return;
    }

    let schema = match crate::site::types_sidecar::parse_file(&sidecar) {
        Ok(schema) => schema,
        Err(diagnostics) => {
            for diagnostic in diagnostics {
                findings.push(format!(
                    "{}:{}:{}: {}",
                    diagnostic.path.display(),
                    diagnostic.line,
                    diagnostic.column,
                    diagnostic.message
                ));
            }
            return;
        }
    };

    for fixture in fixtures {
        for message in validate_fixture_props(&schema, &fixture.props) {
            findings.push(format!("{}: {message}", fixture.test_path.display()));
        }
    }
}

fn validate_fixture_props(
    schema: &insular_core::template::prop_schema::ComponentProps,
    props: &Props,
) -> Vec<String> {
    let mut findings = Vec::new();

    for prop in schema.props() {
        match props.get(&prop.name) {
            None => {
                if !prop.optional {
                    findings.push(format!(
                        "missing required prop `{}` ({})",
                        prop.name, prop.type_text
                    ));
                }
            }
            Some(value) => {
                if let Some(message) = prop.check_fixture_value(value) {
                    findings.push(message);
                }
            }
        }
    }

    for name in props.keys() {
        if schema.prop(name).is_none() {
            findings.push(format!("unknown prop `{name}`"));
        }
    }

    findings
}

fn test_site_root(root: &Path) -> PathBuf {
    for ancestor in root.ancestors() {
        if ancestor.join("insular.json").is_file() {
            return ancestor.to_path_buf();
        }
    }
    root.to_path_buf()
}

fn discover_markdown_component_paths(root: &Path) -> Vec<(String, PathBuf)> {
    let Ok(read_dir) = std::fs::read_dir(root) else {
        return Vec::new();
    };
    let mut entries: Vec<(String, PathBuf)> = Vec::new();

    for entry in read_dir.flatten() {
        let path = entry.path();
        let hidden = path
            .file_name()
            .is_some_and(|name| name.to_string_lossy().starts_with('.'));
        if hidden {
            continue;
        }
        if path.is_file() && is_markdown_component(&path) {
            let name = path
                .file_stem()
                .map(|stem| stem.to_string_lossy().into_owned())
                .unwrap_or_default();
            entries.push((name, path));
            continue;
        }
        if path.is_dir() {
            let dir_name = path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default();
            for extension in ["mdx", "md"] {
                let candidate = path.join(format!("{dir_name}.{extension}"));
                if candidate.is_file() {
                    entries.push((dir_name.clone(), candidate));
                    break;
                }
            }
        }
    }
    entries.sort_by(|left, right| left.0.cmp(&right.0).then(left.1.cmp(&right.1)));
    entries
}

fn is_markdown_component(path: &Path) -> bool {
    matches!(
        path.extension().and_then(|extension| extension.to_str()),
        Some("md" | "mdx")
    )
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markdown_discovery_handles_a_missing_root() {
        let missing =
            std::env::temp_dir().join(format!("insular-run-missing-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&missing);
        assert!(discover_markdown_component_paths(&missing).is_empty());
    }
}
