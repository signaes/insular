//! Component snapshot testing for the `insular test` command.
//!
//! Fixtures live next to components:
//!
//! - Directory component `components/button/button.html`:
//!   `components/button/tests/<name>.test.json` plus
//!   `components/button/tests/<name>.snapshot.{html,js}`.
//!
//! - Flat component `components/card.html`:
//!   `components/tests/card/<name>.test.json` plus
//!   `components/tests/card/<name>.snapshot.{html,js}`.
//!
//! The fixture JSON contains `props` and optional `slots.default` /
//! `slots.named` strings, which are parsed as templates and rendered with the
//! fixture props before being passed to the component under test.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use insular_core::{Props, Slots, Template, Value};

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

    /// The render path itself failed (e.g. JS view codegen unsupported feature).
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
enum SnapshotStatus {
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

/// Run snapshot tests for every component under `root`.
///
/// Missing snapshots are created from the current output and reported in
/// `created`. When `update` is `true`, stale snapshots are also overwritten.
pub fn run(root: &Path, update: bool) -> Result<RunResult, String> {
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
pub fn run_with_options(root: &Path, options: &RunOptions) -> Result<RunResult, String> {
    let mut result = RunResult {
        created: Vec::new(),
        failures: Vec::new(),
    };
    let write_missing = !options.verify;

    for entry in super::components::discover(root) {
        let fixtures = discover_fixtures(root, &entry)?;

        let template = match Template::parse_file(&entry.html_path) {
            Ok(t) => t,
            Err(err) => {
                return Err(format!(
                    "cannot parse {}: {}",
                    entry.html_path.display(),
                    err.diagnostics
                        .into_iter()
                        .map(|d| d.message)
                        .collect::<Vec<_>>()
                        .join("; ")
                ));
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
                match super::js_view_codegen::generate_view(template.analyzed()) {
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
            let salt_usage = super::salt_assets::collect_usage(&rendered_html);
            if !salt_usage.is_empty() {
                let bundle = super::salt_assets::generate_bundle(&salt_usage);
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

fn missing_failure(
    entry: &super::components::ComponentEntry,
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

fn snapshot_path_for(fixture: &Fixture, kind: &'static str) -> PathBuf {
    match kind {
        "html" => fixture.html_snapshot_path.clone(),
        "js" => fixture.js_snapshot_path.clone(),
        "salt" => fixture.salt_snapshot_path.clone(),
        _ => fixture.html_snapshot_path.clone(),
    }
}

/// Discover all fixtures for a component entry.
pub fn discover_fixtures(
    root: &Path,
    entry: &super::components::ComponentEntry,
) -> Result<Vec<Fixture>, String> {
    let tests_dir = tests_dir(root, entry);
    let Ok(entries) = std::fs::read_dir(&tests_dir) else {
        return Ok(Vec::new());
    };

    let mut fixtures = Vec::new();
    for dir_entry in entries.flatten() {
        let path = dir_entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("json") {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()).map(String::from) else {
            continue;
        };
        if !stem.ends_with(".test") {
            continue;
        }
        let fixture_name = stem.strip_suffix(".test").unwrap_or(&stem).to_string();
        let html_snapshot = tests_dir.join(format!("{fixture_name}.snapshot.html"));
        let js_snapshot = tests_dir.join(format!("{fixture_name}.snapshot.js"));
        let salt_snapshot = tests_dir.join(format!("{fixture_name}.snapshot.salt.js"));

        let source = std::fs::read_to_string(&path)
            .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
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
fn tests_dir(root: &Path, entry: &super::components::ComponentEntry) -> PathBuf {
    let relative = super::components::relative_path(root, &entry.html_path).unwrap_or_default();
    let html_parent = entry.html_path.parent().expect("html path has a parent");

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
fn parse_fixture_spec(source: &str, path: &Path) -> Result<FixtureSpec, String> {
    let value = insular_core::json::decode(source)
        .map_err(|e| format!("invalid JSON in {}: {e}", path.display()))?;
    let mut map = match value {
        Value::Map(m) => m,
        _ => return Err(format!("fixture {} must be a JSON object", path.display())),
    };

    let props = match map.remove("props") {
        Some(Value::Map(m)) => m,
        Some(_) => return Err(format!("'props' in {} must be an object", path.display())),
        None => BTreeMap::new(),
    };

    let mut slots = Slots::default();
    if let Some(slot_value) = map.remove("slots") {
        let slot_map = match slot_value {
            Value::Map(m) => m,
            _ => return Err(format!("'slots' in {} must be an object", path.display())),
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
    }

    let js = match map.remove("js") {
        Some(Value::Bool(b)) => b,
        Some(_) => return Err(format!("'js' in {} must be a boolean", path.display())),
        None => true,
    };

    Ok(FixtureSpec { props, slots, js })
}

/// Parse a slot string from the fixture into a sequence of `mrk::Node`s.
///
/// Slot strings are treated as already-rendered HTML fragments: they are parsed
/// but not re-rendered through the interpreter, so props inside them are not
/// evaluated. This keeps fixtures simple and deterministic.
fn parse_slot_nodes(value: &Value, path: &Path) -> Result<Vec<mrk::Node>, String> {
    let html = match value {
        Value::Str(s) => s.clone(),
        _ => return Err(format!("slot value in {} must be a string", path.display())),
    };
    let nodes = mrk_html::parse_fragment(&html)
        .map_err(|e| format!("cannot parse slot in {}: {e}", path.display()))?;
    Ok(nodes.iter().map(mrk_html::to_mrk).collect())
}

/// Compare `actual` against the snapshot at `path`.
///
/// Missing snapshots are created when `write_missing` is `true`. Stale
/// snapshots are overwritten only when `update` is `true`.
fn check_snapshot(path: &Path, actual: &str, update: bool, write_missing: bool) -> SnapshotStatus {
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_dir() -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("insular-test-runner-{n}"));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    fn write_file(path: &Path, content: &str) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, content).unwrap();
    }

    #[test]
    fn run_matches_html_snapshot_for_flat_component() {
        let dir = temp_dir();
        write_file(&dir.join("button.html"), "<button>{{ label }}</button>");
        write_file(
            &dir.join("tests/button/default.test.json"),
            r#"{"props":{"label":"Hi"}}"#,
        );
        write_file(
            &dir.join("tests/button/default.snapshot.html"),
            "<button>Hi</button>",
        );

        let result = run(&dir, false).unwrap();
        assert!(result.failures.is_empty());
    }

    #[test]
    fn run_reports_html_mismatch() {
        let dir = temp_dir();
        write_file(&dir.join("button.html"), "<button>{{ label }}</button>");
        write_file(
            &dir.join("tests/button/default.test.json"),
            r#"{"props":{"label":"Hi"}}"#,
        );
        write_file(
            &dir.join("tests/button/default.snapshot.html"),
            "<button>Bye</button>",
        );

        let result = run(&dir, false).unwrap();
        assert_eq!(result.failures.len(), 1);
        assert_eq!(result.failures[0].component, "button");
        assert_eq!(result.failures[0].fixture, "default");
        assert_eq!(result.failures[0].kind, "html");
        assert!(
            matches!(result.failures[0].outcome, SnapshotOutcome::Mismatch { .. }),
            "expected mismatch, got {:?}",
            result.failures[0].outcome
        );
    }

    #[test]
    fn run_updates_missing_snapshots() {
        let dir = temp_dir();
        write_file(&dir.join("button.html"), "<button>{{ label }}</button>");
        write_file(
            &dir.join("tests/button/default.test.json"),
            r#"{"props":{"label":"Hi"}}"#,
        );

        let result = run(&dir, true).unwrap();
        assert!(result.failures.is_empty());
        assert!(!result.created.is_empty());
        assert_eq!(
            fs::read_to_string(dir.join("tests/button/default.snapshot.html")).unwrap(),
            "<button>Hi</button>"
        );
        assert!(dir.join("tests/button/default.snapshot.js").is_file());
    }

    #[test]
    fn run_matches_directory_component() {
        let dir = temp_dir();
        write_file(
            &dir.join("card/card.html"),
            "<article>{{ title }}</article>",
        );
        write_file(
            &dir.join("card/tests/default.test.json"),
            r#"{"props":{"title":"Hello"}}"#,
        );
        write_file(
            &dir.join("card/tests/default.snapshot.html"),
            "<article>Hello</article>",
        );

        let result = run(&dir, false).unwrap();
        assert!(result.failures.is_empty());
    }

    #[test]
    fn run_renders_slot_content() {
        let dir = temp_dir();
        write_file(&dir.join("card.html"), "<article><slot></slot></article>");
        write_file(
            &dir.join("tests/card/default.test.json"),
            r#"{"slots":{"default":"<span>icon</span>"}}"#,
        );
        write_file(
            &dir.join("tests/card/default.snapshot.html"),
            "<article><span>icon</span></article>",
        );

        let result = run(&dir, false).unwrap();
        assert!(result.failures.is_empty());
    }

    #[test]
    fn run_generates_salt_bundle_snapshot_when_salt_is_used() {
        let dir = temp_dir();
        write_file(
            &dir.join("dropdown.html"),
            r#"<div><button @click.prevent-default="toggle('.menu', 'open')">Open</button><div class="menu">Items</div></div>"#,
        );
        write_file(
            &dir.join("tests/dropdown/default.test.json"),
            r#"{"js":false}"#,
        );
        write_file(
            &dir.join("tests/dropdown/default.snapshot.html"),
            r#"<div><button data-insular-salt-click='{"m":["prevent-default"],"f":[],"a":["toggle",".menu","open"]}'>Open</button><div class="menu">Items</div></div>"#,
        );

        let result = run(&dir, true).unwrap();
        assert!(result.failures.is_empty());

        let salt_snapshot =
            fs::read_to_string(dir.join("tests/dropdown/default.snapshot.salt.js")).unwrap();
        assert!(salt_snapshot.contains("function toggle("));
        assert!(salt_snapshot.contains("function preventDefault("));
        assert!(salt_snapshot.contains("\"toggle\": toggle"));
        assert!(salt_snapshot.contains("mount(document, saltRegistry)"));
    }

    #[test]
    fn run_reports_salt_bundle_mismatch() {
        let dir = temp_dir();
        write_file(
            &dir.join("dropdown.html"),
            r#"<div><button @click="toggle('.menu', 'open')">Open</button></div>"#,
        );
        write_file(
            &dir.join("tests/dropdown/default.test.json"),
            r#"{"js":false}"#,
        );
        write_file(
            &dir.join("tests/dropdown/default.snapshot.html"),
            r#"<div><button data-insular-salt-click="{&quot;a&quot;:[&quot;toggle&quot;,&quot;.menu&quot;,&quot;open&quot;],&quot;f&quot;:[],&quot;m&quot;:[]}">Open</button></div>"#,
        );
        write_file(
            &dir.join("tests/dropdown/default.snapshot.salt.js"),
            "// stale bundle\n",
        );

        let result = run(&dir, false).unwrap();
        assert_eq!(result.failures.len(), 1);
        assert_eq!(result.failures[0].component, "dropdown");
        assert_eq!(result.failures[0].fixture, "default");
        assert_eq!(result.failures[0].kind, "salt");
        assert!(
            matches!(result.failures[0].outcome, SnapshotOutcome::Mismatch { .. }),
            "expected mismatch, got {:?}",
            result.failures[0].outcome
        );
    }

    #[test]
    fn run_creates_missing_html_snapshot_without_update() {
        let dir = temp_dir();
        write_file(&dir.join("button.html"), "<button>{{ label }}</button>");
        write_file(
            &dir.join("tests/button/default.test.json"),
            r#"{"props":{"label":"Hi"},"js":false}"#,
        );

        let result = run(&dir, false).unwrap();
        assert!(result.failures.is_empty());
        let html_created = result
            .created
            .iter()
            .any(|c| c.component == "button" && c.fixture == "default" && c.kind == "html");
        assert!(html_created, "expected HTML snapshot to be created");
        assert!(
            !dir.join("tests/button/default.snapshot.js").exists(),
            "JS snapshot should not be created when js is false"
        );
        assert_eq!(
            fs::read_to_string(dir.join("tests/button/default.snapshot.html")).unwrap(),
            "<button>Hi</button>"
        );
    }

    #[test]
    fn run_creates_missing_js_snapshot_without_update() {
        let dir = temp_dir();
        write_file(&dir.join("button.html"), "<button>{{ label }}</button>");
        write_file(
            &dir.join("tests/button/default.test.json"),
            r#"{"props":{"label":"Hi"},"js":true}"#,
        );

        let result = run(&dir, false).unwrap();
        assert!(result.failures.is_empty());
        let js_created = result
            .created
            .iter()
            .any(|c| c.component == "button" && c.fixture == "default" && c.kind == "js");
        assert!(js_created, "expected JS snapshot to be created");
        assert!(dir.join("tests/button/default.snapshot.js").is_file());
    }

    #[test]
    fn run_update_overwrites_existing_mismatch() {
        let dir = temp_dir();
        write_file(&dir.join("button.html"), "<button>{{ label }}</button>");
        write_file(
            &dir.join("tests/button/default.test.json"),
            r#"{"props":{"label":"Hi"}}"#,
        );
        write_file(
            &dir.join("tests/button/default.snapshot.html"),
            "<button>Bye</button>",
        );

        let result = run(&dir, true).unwrap();
        assert!(result.failures.is_empty());
        let html_updated = result
            .created
            .iter()
            .any(|c| c.component == "button" && c.fixture == "default" && c.kind == "html");
        assert!(html_updated, "expected HTML snapshot to be updated");
        assert_eq!(
            fs::read_to_string(dir.join("tests/button/default.snapshot.html")).unwrap(),
            "<button>Hi</button>"
        );
    }

    #[test]
    fn run_with_options_verify_fails_on_missing_snapshot() {
        let dir = temp_dir();
        write_file(&dir.join("button.html"), "<button>{{ label }}</button>");
        write_file(
            &dir.join("tests/button/default.test.json"),
            r#"{"props":{"label":"Hi"},"js":false}"#,
        );

        let result = run_with_options(
            &dir,
            &RunOptions {
                update: false,
                verify: true,
            },
        )
        .unwrap();
        assert_eq!(result.failures.len(), 1);
        assert_eq!(result.failures[0].outcome, SnapshotOutcome::Missing);
        assert!(
            result.created.is_empty(),
            "verify mode must not create snapshots"
        );
        assert!(
            !dir.join("tests/button/default.snapshot.html").exists(),
            "verify mode must not write snapshots"
        );
    }

    #[test]
    fn run_with_options_verify_succeeds_when_snapshots_exist() {
        let dir = temp_dir();
        write_file(&dir.join("button.html"), "<button>{{ label }}</button>");
        write_file(
            &dir.join("tests/button/default.test.json"),
            r#"{"props":{"label":"Hi"},"js":false}"#,
        );
        write_file(
            &dir.join("tests/button/default.snapshot.html"),
            "<button>Hi</button>",
        );

        let result = run_with_options(
            &dir,
            &RunOptions {
                update: false,
                verify: true,
            },
        )
        .unwrap();
        assert!(result.failures.is_empty());
        assert!(result.created.is_empty());
    }
}
