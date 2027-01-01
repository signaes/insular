use super::*;

use crate::site::components::ComponentEntry;
use crate::site::test_runner::snapshots::{check_snapshot, snapshot_path_for};

fn entry_for(_root: &Path, name: &str, html: &Path) -> ComponentEntry {
    ComponentEntry {
        name: name.to_string(),
        html_path: html.to_path_buf(),
        css_path: None,
        script: None,
    }
}

fn fixture_dir() -> PathBuf {
    let dir = temp_dir();
    write_file(&dir.join("button.html"), "<button>{{ label }}</button>");
    dir
}

#[test]
fn run_reports_template_parse_errors() {
    let dir = temp_dir();
    write_file(&dir.join("bad.html"), r#"<div :unknown="x"></div>"#);
    let err = run(&dir, false).unwrap_err();
    assert!(
        matches!(err, TestRunnerError::TemplateParse { .. }),
        "{err}"
    );
    assert!(err.to_string().contains("cannot parse"));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn run_reports_js_missing_mismatch_and_codegen_errors() {
    let dir = fixture_dir();
    write_file(
        &dir.join("tests/button/default.test.json"),
        r#"{"props":{"label":"Hi"},"js":true}"#,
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
    assert_eq!(result.failures.len(), 1);
    assert_eq!(result.failures[0].kind, "js");
    assert_eq!(result.failures[0].outcome, SnapshotOutcome::Missing);

    write_file(&dir.join("tests/button/default.snapshot.js"), "// stale\n");
    let result = run(&dir, false).unwrap();
    assert_eq!(result.failures.len(), 1);
    assert_eq!(result.failures[0].kind, "js");
    assert!(matches!(
        result.failures[0].outcome,
        SnapshotOutcome::Mismatch { .. }
    ));

    write_file(
        &dir.join("tests/button/default.test.json"),
        r#"{"js":true}"#,
    );
    let result = run(&dir, true).unwrap();
    assert!(result.failures.is_empty());
    let result = run(&dir, false).unwrap();
    assert!(result.failures.is_empty());

    let bad_dir = temp_dir();
    write_file(&bad_dir.join("bad.html"), "<p>A</p><p>B</p>");
    write_file(
        &bad_dir.join("tests/bad/default.test.json"),
        r#"{"js":true}"#,
    );
    write_file(
        &bad_dir.join("tests/bad/default.snapshot.html"),
        "<p>A</p><p>B</p>",
    );
    let result = run(&bad_dir, false).unwrap();
    assert_eq!(result.failures.len(), 1);
    assert_eq!(result.failures[0].kind, "js");
    assert_eq!(result.failures[0].outcome, SnapshotOutcome::Error);
    assert!(
        result.failures[0]
            .message
            .contains("JS view codegen failed")
    );

    let _ = fs::remove_dir_all(&dir);
    let _ = fs::remove_dir_all(&bad_dir);
}

#[test]
fn run_reports_salt_missing_and_matched_snapshots() {
    let dir = temp_dir();
    write_file(
        &dir.join("dropdown.html"),
        r#"<div><button @click="toggle('.menu', 'open')">Open</button></div>"#,
    );
    write_file(
        &dir.join("tests/dropdown/default.test.json"),
        r#"{"js":false}"#,
    );
    let result = run(&dir, true).unwrap();
    assert!(result.failures.is_empty());
    fs::remove_file(dir.join("tests/dropdown/default.snapshot.salt.js")).unwrap();
    let result = run_with_options(
        &dir,
        &RunOptions {
            update: false,
            verify: true,
        },
    )
    .unwrap();
    assert_eq!(result.failures.len(), 1);
    assert_eq!(result.failures[0].kind, "salt");
    assert_eq!(result.failures[0].outcome, SnapshotOutcome::Missing);

    let result = run(&dir, true).unwrap();
    assert!(result.failures.is_empty());
    let result = run(&dir, false).unwrap();
    assert!(result.failures.is_empty());

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn discover_fixtures_reports_every_fixture_error() {
    let cases = [
        ("{bad", "invalid JSON"),
        ("[]", "must be a JSON object"),
        (r#"{"props":[]}"#, "'props' in"),
        (r#"{"slots":[]}"#, "'slots' in"),
        (r#"{"slots":{"default":1}}"#, "slot value in"),
        (
            r#"{"slots":{"default":"<!DOCTYPE html>"}}"#,
            "cannot parse slot in",
        ),
        (r#"{"js":"yes"}"#, "'js' in"),
    ];
    for (content, expected) in cases {
        let dir = temp_dir();
        write_file(&dir.join("button.html"), "<button></button>");
        let path = dir.join("tests/button/default.test.json");
        write_file(&path, content);
        let entry = entry_for(&dir, "button", &dir.join("button.html"));
        let err = discover_fixtures(&dir, &entry).unwrap_err();
        assert!(err.to_string().contains(expected), "{content}: {err}");
        let _ = fs::remove_dir_all(&dir);
    }
}

#[test]
fn discover_fixtures_skips_unrelated_files_and_parses_named_slots() {
    let dir = temp_dir();
    write_file(&dir.join("button.html"), "<button></button>");
    let entry = entry_for(&dir, "button", &dir.join("button.html"));
    write_file(
        &dir.join("tests/button/default.test.json"),
        r#"{"slots":{"named":{"header":"<span>H</span>"}}}"#,
    );
    write_file(&dir.join("tests/button/notes.json"), "{}");
    write_file(&dir.join("tests/button/README.txt"), "notes");

    let fixtures = discover_fixtures(&dir, &entry).unwrap();
    assert_eq!(fixtures.len(), 1);
    assert_eq!(fixtures[0].slots.named.get("header").map(Vec::len), Some(1));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn discover_fixtures_handles_read_errors_and_non_utf8_stems() {
    use std::ffi::OsString;
    use std::os::unix::ffi::OsStringExt;
    use std::os::unix::fs::PermissionsExt;

    let dir = temp_dir();
    write_file(&dir.join("button.html"), "<button></button>");
    let entry = entry_for(&dir, "button", &dir.join("button.html"));
    let path = dir.join("tests/button/default.test.json");
    write_file(&path, "{}");
    fs::set_permissions(&path, fs::Permissions::from_mode(0o000)).unwrap();
    let err = discover_fixtures(&dir, &entry).unwrap_err();
    assert!(err.to_string().contains("cannot read"));
    fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
    fs::remove_file(&path).unwrap();

    let weird = dir
        .join("tests/button")
        .join(OsString::from_vec(vec![0xff, b'.', b'j', b's', b'o', b'n']));
    if fs::write(&weird, "{}").is_ok() {
        let fixtures = discover_fixtures(&dir, &entry).unwrap();
        assert!(fixtures.is_empty());
    }

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn discover_fixtures_supports_parentless_component_paths() {
    let dir = temp_dir();
    write_file(&dir.join("tests/flat/default.test.json"), "{}");
    let entry = entry_for(&dir, "flat", Path::new(""));
    let fixtures = discover_fixtures(&dir, &entry).unwrap();
    assert_eq!(fixtures.len(), 1);
    assert_eq!(fixtures[0].name, "default");

    write_file(&dir.join("tests/flat/alpha.test.json"), "{}");
    write_file(&dir.join("tests/flat/zeta.test.json"), "{}");
    let fixtures = discover_fixtures(&dir, &entry).unwrap();
    let names: Vec<_> = fixtures.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names, vec!["alpha", "default", "zeta"]);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn snapshot_helpers_cover_kinds_and_parentless_writes() {
    let fixture = Fixture {
        name: "default".to_string(),
        test_path: PathBuf::from("a.test.json"),
        html_snapshot_path: PathBuf::from("a.snapshot.html"),
        js_snapshot_path: PathBuf::from("a.snapshot.js"),
        salt_snapshot_path: PathBuf::from("a.snapshot.salt.js"),
        props: BTreeMap::new(),
        slots: Slots::default(),
        js: true,
    };
    assert_eq!(snapshot_path_for(&fixture, "js"), fixture.js_snapshot_path);
    assert_eq!(
        snapshot_path_for(&fixture, "salt"),
        fixture.salt_snapshot_path
    );
    assert_eq!(
        snapshot_path_for(&fixture, "other"),
        fixture.html_snapshot_path
    );

    let error = check_snapshot(Path::new(""), "content", false, true).unwrap_err();
    assert!(
        error.to_string().contains("cannot write snapshot"),
        "{error}"
    );
    assert!(std::error::Error::source(&error).is_some());
}

#[test]
fn check_snapshot_propagates_write_errors_naming_path() {
    use std::os::unix::fs::PermissionsExt;

    let dir = temp_dir();

    let blocked = dir.join("blocked.snapshot.html");
    fs::create_dir_all(&blocked).unwrap();
    let error = check_snapshot(&blocked, "<p>new</p>", false, true).unwrap_err();
    let message = error.to_string();
    assert!(message.contains("cannot write snapshot"), "{message}");
    assert!(
        message.contains(&blocked.display().to_string()),
        "{message}"
    );
    assert!(std::error::Error::source(&error).is_some());

    let stale = dir.join("stale.snapshot.html");
    write_file(&stale, "<p>old</p>");
    fs::set_permissions(&stale, fs::Permissions::from_mode(0o444)).unwrap();
    let error = check_snapshot(&stale, "<p>new</p>", true, false).unwrap_err();
    assert!(
        error.to_string().contains(&stale.display().to_string()),
        "{error}"
    );
    assert_eq!(fs::read_to_string(&stale).unwrap(), "<p>old</p>");
    fs::set_permissions(&stale, fs::Permissions::from_mode(0o644)).unwrap();

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn run_reports_snapshot_write_failures_naming_path() {
    use std::os::unix::fs::PermissionsExt;

    let dir = temp_dir();
    write_file(&dir.join("button.html"), "<button>{{ label }}</button>");
    write_file(
        &dir.join("tests/button/default.test.json"),
        r#"{"props":{"label":"Hi"},"js":false}"#,
    );
    let blocked = dir.join("tests/button/default.snapshot.html");
    fs::create_dir_all(&blocked).unwrap();

    let result = run(&dir, false).unwrap();
    assert!(result.created.is_empty());
    assert_eq!(result.failures.len(), 1);
    let failure = &result.failures[0];
    assert_eq!(failure.component, "button");
    assert_eq!(failure.fixture, "default");
    assert_eq!(failure.kind, "html");
    assert_eq!(failure.outcome, SnapshotOutcome::Error);
    assert_eq!(failure.snapshot_path, blocked);
    assert!(
        failure.message.contains(&blocked.display().to_string()),
        "{}",
        failure.message
    );
    assert!(
        failure.message.contains("snapshot write failed"),
        "{}",
        failure.message
    );
    let _ = fs::remove_dir_all(&dir);

    let update_dir = temp_dir();
    write_file(&update_dir.join("button.html"), "<button>Hi</button>");
    write_file(
        &update_dir.join("tests/button/default.test.json"),
        r#"{"js":false}"#,
    );
    let stale = update_dir.join("tests/button/default.snapshot.html");
    write_file(&stale, "<button>Bye</button>");
    fs::set_permissions(&stale, fs::Permissions::from_mode(0o444)).unwrap();

    let result = run(&update_dir, true).unwrap();
    assert!(result.created.is_empty());
    assert_eq!(result.failures.len(), 1);
    assert_eq!(result.failures[0].outcome, SnapshotOutcome::Error);
    assert!(
        result.failures[0]
            .message
            .contains(&stale.display().to_string()),
        "{}",
        result.failures[0].message
    );
    assert_eq!(fs::read_to_string(&stale).unwrap(), "<button>Bye</button>");

    fs::set_permissions(&stale, fs::Permissions::from_mode(0o644)).unwrap();
    let _ = fs::remove_dir_all(&update_dir);
}

#[test]
fn run_renders_tsx_component_fixtures_and_snapshots() {
    let dir = temp_dir();
    write_file(
        &dir.join("counter-card.tsx"),
        r#"type Props = { label: string };
const render = ({ props }: { props: Props }) => (
  <article class="card"><p>{props.label}</p></article>
);
export const CounterCard = defineComponent({ name: "counter-card", transitions: {}, render });
"#,
    );
    write_file(
        &dir.join("tests/counter-card/default.test.json"),
        r#"{"props":{"label":"Oi"},"js":false}"#,
    );
    let created = run(&dir, true).unwrap();
    assert!(created.failures.is_empty(), "{created:?}");
    assert_eq!(created.created.len(), 1);
    let snapshot =
        fs::read_to_string(dir.join("tests/counter-card/default.snapshot.html")).unwrap();
    assert_eq!(snapshot, "<article class=\"card\"><p>Oi</p></article>");
    let verified = run_with_options(
        &dir,
        &RunOptions {
            update: false,
            verify: true,
        },
    )
    .unwrap();
    assert!(verified.failures.is_empty(), "{verified:?}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn run_snapshots_tsx_state_variants() {
    let dir = temp_dir();
    write_file(
        &dir.join("status-card.tsx"),
        r#"type Props = { label: string };
type State = { kind: "closed" | "open" };
const statusState = state<State>()({
  initial: { kind: "closed" },
  variants: [{ kind: "closed" }, { kind: "open" }],
});
const render = ({ props, state }: { props: Props; state: State }) => (
  <div>
    {state.kind === "open" ? <p>{props.label}</p> : <p>Closed</p>}
  </div>
);
export const StatusCard = defineComponent({
  name: "status-card",
  state: statusState,
  transitions: {},
  render,
});
"#,
    );
    write_file(
        &dir.join("tests/status-card/default.test.json"),
        r#"{"props":{"label":"Aberto"},"js":false}"#,
    );
    let created = run(&dir, true).unwrap();
    assert!(created.failures.is_empty(), "{created:?}");
    assert_eq!(created.created.len(), 2);
    let closed = fs::read_to_string(dir.join("tests/status-card/default.snapshot.html")).unwrap();
    assert_eq!(closed, "<div><p>Closed</p></div>");
    let open =
        fs::read_to_string(dir.join("tests/status-card/default.state-1.snapshot.html")).unwrap();
    assert_eq!(open, "<div><p>Aberto</p></div>");
    let verified = run_with_options(
        &dir,
        &RunOptions {
            update: false,
            verify: true,
        },
    )
    .unwrap();
    assert!(verified.failures.is_empty(), "{verified:?}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn run_renders_tsx_component_fixture_with_json_import() {
    let dir = temp_dir();
    write_file(
        &dir.join("data.json"),
        r#"{"title":"Oi","nested":{"count":2}}"#,
    );
    write_file(
        &dir.join("data-card.tsx"),
        r#"import data from "./data.json";
type Props = { label: string };
const render = ({ props }: { props: Props }) => (
  <article><p>{props.label}</p><b>{data.title}</b><i>{data.nested.count}</i></article>
);
export const DataCard = defineComponent({ name: "data-card", transitions: {}, render });
"#,
    );
    write_file(
        &dir.join("tests/data-card/default.test.json"),
        r#"{"props":{"label":"Hi"},"js":false}"#,
    );
    let result = run(&dir, true).unwrap();
    assert!(result.failures.is_empty(), "{result:?}");
    let snapshot = fs::read_to_string(dir.join("tests/data-card/default.snapshot.html")).unwrap();
    assert_eq!(snapshot, "<article><p>Hi</p><b>Oi</b><i>2</i></article>");
    let verified = run_with_options(
        &dir,
        &RunOptions {
            update: false,
            verify: true,
        },
    )
    .unwrap();
    assert!(verified.failures.is_empty(), "{verified:?}");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn run_reports_tsx_compile_and_template_parse_errors() {
    let dir = temp_dir();
    write_file(
        &dir.join("broken.tsx"),
        "export const Broken = defineComponent({ name: \"broken\" });",
    );
    let error = run(&dir, false).expect_err("invalid tsx should fail");
    assert!(matches!(error, TestRunnerError::TemplateParse { .. }));
    assert!(error.to_string().contains("TSX"), "{error}");
    let _ = fs::remove_dir_all(&dir);

    let dir = temp_dir();
    write_file(
        &dir.join("ordering.tsx"),
        r#"type Props = { a: number };
const render = ({ props }: { props: Props }) => <p>{props.a < 2}</p>;
export const Ordering = defineComponent({ name: "ordering", transitions: {}, render });
"#,
    );
    let error = run(&dir, false).expect_err("invalid generated template should fail");
    assert!(matches!(error, TestRunnerError::TemplateParse { .. }));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn run_converts_all_primitive_and_array_tsx_state_values() {
    let dir = temp_dir();
    write_file(
        &dir.join("state-card.tsx"),
        r#"type State = unknown;
const stateSpec = state<State>()({
  initial: ["a", "b"],
  variants: [true, false, null, 1, 1.5],
});
const render = ({ state }: any) => <p>{state}</p>;
export const StateCard = defineComponent({
  name: "state-card",
  state: stateSpec,
  transitions: {},
  render,
});
"#,
    );
    write_file(
        &dir.join("tests/state-card/default.test.json"),
        r#"{"js":false}"#,
    );
    let result = run(&dir, true).unwrap();
    assert!(result.failures.is_empty(), "{result:?}");
    assert_eq!(result.created.len(), 6);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn run_handles_non_directory_root() {
    let root = temp_dir().join("missing");
    let result = run(&root, false).unwrap();
    assert!(result.failures.is_empty());
    assert!(result.created.is_empty());
}

#[test]
fn run_tsx_state_from_json_import_under_site_root() {
    let site = temp_dir();
    write_file(&site.join("insular.json"), "{}");
    write_file(
        &site.join("shared/data.json"),
        r#"{"initial":{"count":3},"variants":[{"count":3},{"count":5}]}"#,
    );
    write_file(
        &site.join("components/counter.tsx"),
        r#"import { defineComponent, state } from "@insular/runtime";
import data from "../shared/data.json";
type State = { count: number };
const counterState = state<State>()({ initial: data.initial, variants: data.variants });
const render = ({ state }: { state: State }) => <p>{state.count}</p>;
export const Counter = defineComponent({ name: "counter", state: counterState, transitions: {}, render });
"#,
    );
    write_file(
        &site.join("components/tests/counter/default.test.json"),
        r#"{"js":false}"#,
    );
    let components = site.join("components");
    let created = run(&components, true).unwrap();
    assert!(created.failures.is_empty(), "{created:?}");
    assert_eq!(created.created.len(), 2);
    let initial =
        fs::read_to_string(components.join("tests/counter/default.snapshot.html")).unwrap();
    assert_eq!(initial, "<p>3</p>");
    let variant =
        fs::read_to_string(components.join("tests/counter/default.state-1.snapshot.html")).unwrap();
    assert_eq!(variant, "<p>5</p>");
    let _ = fs::remove_dir_all(&site);
}
