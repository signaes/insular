use super::*;

/// Discover all fixtures for a component entry.
pub fn discover_fixtures(
    root: &Path,
    entry: &crate::site::components::ComponentEntry,
) -> Result<Vec<Fixture>, TestRunnerError> {
    let tests_dir = tests_dir(root, entry);
    let Ok(entries) = std::fs::read_dir(&tests_dir) else {
        return Ok(Vec::new());
    };

    let mut fixtures = Vec::new();

    let fixture_files: Vec<_> = entries
        .flatten()
        .filter_map(|dir_entry| {
            let path = dir_entry.path();

            if path.extension().and_then(|s| s.to_str()) != Some("json") {
                return None;
            }
            let stem = path.file_stem().and_then(|s| s.to_str())?.to_string();

            if !stem.ends_with(".test") {
                return None;
            }
            Some((path, stem))
        })
        .collect();

    for (path, stem) in fixture_files {
        let fixture_name = stem.strip_suffix(".test").unwrap_or(&stem).to_string();
        let html_snapshot = tests_dir.join(format!("{fixture_name}.snapshot.html"));
        let js_snapshot = tests_dir.join(format!("{fixture_name}.snapshot.js"));
        let salt_snapshot = tests_dir.join(format!("{fixture_name}.snapshot.salt.js"));

        let source =
            std::fs::read_to_string(&path).map_err(|source| TestRunnerError::ReadFixture {
                path: path.clone(),
                source,
            })?;
        let spec = parse_fixture_spec(&source, &path)?;

        fixtures.push(Fixture {
            name: fixture_name,
            test_path: path,
            html_snapshot_path: html_snapshot,
            js_snapshot_path: js_snapshot,
            salt_snapshot_path: salt_snapshot,
            props: spec.props,
            slots: spec.slots,
            js: spec.js,
        });
    }

    fixtures.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(fixtures)
}

/// Return the directory that holds a component's fixtures.
fn tests_dir(root: &Path, entry: &crate::site::components::ComponentEntry) -> PathBuf {
    let relative =
        crate::site::components::relative_path(root, &entry.html_path).unwrap_or_default();
    let Some(html_parent) = entry.html_path.parent() else {
        return root.join("tests").join(&entry.name);
    };

    if relative.contains('/') {
        // Directory component: tests live inside the component directory.
        html_parent.join("tests")
    } else {
        // Flat component: tests live under components/tests/<name>/.
        root.join("tests").join(&entry.name)
    }
}

/// Parsed contents of a `.test.json` file.
struct FixtureSpec {
    props: Props,
    slots: Slots,
    js: bool,
}

/// Parse a fixture JSON file into props and rendered slot contents.
fn parse_fixture_spec(source: &str, path: &Path) -> Result<FixtureSpec, TestRunnerError> {
    let value =
        insular_core::json::decode(source).map_err(|source| TestRunnerError::InvalidJson {
            path: path.to_path_buf(),
            source,
        })?;
    let mut map = match value {
        Value::Map(m) => m,
        _ => {
            return Err(TestRunnerError::FixtureNotObject {
                path: path.to_path_buf(),
            });
        }
    };

    let props = match map.remove("props") {
        Some(Value::Map(m)) => m,
        Some(_) => {
            return Err(TestRunnerError::PropsNotObject {
                path: path.to_path_buf(),
            });
        }
        None => BTreeMap::new(),
    };

    let slots = parse_slots(&mut map, path)?;

    let js = match map.remove("js") {
        Some(Value::Bool(b)) => b,
        Some(_) => {
            return Err(TestRunnerError::JsNotBoolean {
                path: path.to_path_buf(),
            });
        }
        None => true,
    };

    Ok(FixtureSpec { props, slots, js })
}

fn parse_slots(map: &mut BTreeMap<String, Value>, path: &Path) -> Result<Slots, TestRunnerError> {
    let mut slots = Slots::default();
    let Some(slot_value) = map.remove("slots") else {
        return Ok(slots);
    };

    let slot_map = match slot_value {
        Value::Map(m) => m,
        _ => {
            return Err(TestRunnerError::SlotsNotObject {
                path: path.to_path_buf(),
            });
        }
    };

    if let Some(default) = slot_map.get("default") {
        let nodes = parse_slot_nodes(default, path)?;
        slots.default.extend(nodes);
    }

    if let Some(Value::Map(named)) = slot_map.get("named") {
        for (name, value) in named {
            let nodes = parse_slot_nodes(value, path)?;
            slots.named.entry(name.clone()).or_default().extend(nodes);
        }
    }

    Ok(slots)
}

/// Parse a slot string from the fixture into a sequence of `mrk::Node`s.
///
/// Slot strings are treated as already-rendered HTML fragments: they are parsed
/// but not re-rendered through the interpreter, so props inside them are not
/// evaluated. This keeps fixtures simple and deterministic.
fn parse_slot_nodes(value: &Value, path: &Path) -> Result<Vec<mrk::Node>, TestRunnerError> {
    let html = match value {
        Value::Str(s) => s.clone(),
        _ => {
            return Err(TestRunnerError::SlotNotString {
                path: path.to_path_buf(),
            });
        }
    };
    let nodes =
        mrk_parse_html::parse_fragment(&html).map_err(|err| TestRunnerError::InvalidSlotHtml {
            path: path.to_path_buf(),
            message: err.to_string(),
        })?;
    Ok(nodes.iter().map(mrk_parse_html::to_mrk).collect())
}
