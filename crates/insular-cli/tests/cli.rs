#![allow(clippy::unwrap_used, clippy::expect_used)] // Tests fail fast by panicking; production paths deny both lints.

use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn temp_dir(name: &str) -> PathBuf {
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!(
        "insular-cli-test-{name}-{}-{n}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write_file(path: &Path, content: &str) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    std::fs::write(path, content).unwrap();
}

fn run(cwd: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_insular"))
        .args(args)
        .current_dir(cwd)
        .output()
        .unwrap()
}

fn run_with_path(cwd: &Path, args: &[&str], path: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_insular"))
        .args(args)
        .current_dir(cwd)
        .env("PATH", path)
        .output()
        .unwrap()
}

fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

fn scaffold_site(base: &Path, name: &str) -> PathBuf {
    let site = base.join(name);
    let out = run(base, &["new", site.to_str().unwrap()]);
    assert!(out.status.success(), "{}", stderr(&out));
    site
}

#[test]
fn basic_commands_cover_text_json_and_errors() {
    let base = temp_dir("basic");
    let site = scaffold_site(&base, "site");
    assert!(stdout(&run(&base, &["new", site.to_str().unwrap()])).is_empty());

    let existing = run(&base, &["new", site.to_str().unwrap()]);
    assert!(!existing.status.success());
    assert!(stderr(&existing).contains("already exists"));

    write_file(&base.join("blocker"), "x");
    let bad_new = run(&base, &["new", base.join("blocker/site").to_str().unwrap()]);
    assert!(!bad_new.status.success());
    assert!(stderr(&bad_new).contains("cannot create site"));

    let site_str = site.to_str().unwrap();
    for args in [
        vec!["check", site_str],
        vec!["--json", "check", site_str],
        vec!["status", site_str],
        vec!["--json", "status", site_str],
        vec!["health", site_str],
        vec!["--json", "health", site_str],
        vec!["build", site_str, "--dry-run"],
        vec!["build", site_str, "--no-clean"],
        vec!["build", site_str, "--out", "custom-out"],
        vec!["version"],
        vec!["--json", "version"],
        vec!["completions", "bash"],
        vec!["docs", "--list"],
        vec!["docs", "salt"],
        vec!["docs", "--search", "component"],
        vec!["man"],
        vec!["man", "salt"],
    ] {
        let out = run(&base, &args);
        assert!(out.status.success(), "{args:?}: {}", stderr(&out));
    }

    for args in [
        vec!["docs", "nope"],
        vec!["docs", "--search", "xyzzy-not-in-docs"],
        vec!["man", "nope"],
    ] {
        let out = run(&base, &args);
        assert!(!out.status.success(), "{args:?}");
    }

    let empty = temp_dir("empty");
    let empty_check = run(&base, &["check", empty.to_str().unwrap()]);
    assert!(!empty_check.status.success());
    assert!(stderr(&empty_check).contains("no site detected"));

    let missing_status = run(&base, &["status", base.join("missing").to_str().unwrap()]);
    assert!(!missing_status.status.success());
    let missing_health = run(&base, &["health", base.join("missing").to_str().unwrap()]);
    assert!(!missing_health.status.success());

    let bad_site = temp_dir("bad-site");
    write_file(&bad_site.join("insular.json"), "not json");
    let bad_check = run(&base, &["check", bad_site.to_str().unwrap()]);
    assert!(!bad_check.status.success());
    let bad_build = run(&base, &["build", bad_site.to_str().unwrap()]);
    assert!(!bad_build.status.success());

    let component_dir = temp_dir("component-tree");
    write_file(&component_dir.join("button.html"), "<button>Hi</button>");
    let ok_check = run(&base, &["check", component_dir.to_str().unwrap()]);
    assert!(ok_check.status.success());

    let broken_dir = temp_dir("broken-tree");
    write_file(&broken_dir.join("button.html"), "<button :else>");
    for args in [
        vec!["check", broken_dir.to_str().unwrap()],
        vec!["--json", "check", broken_dir.to_str().unwrap()],
    ] {
        let out = run(&base, &args);
        assert!(!out.status.success(), "{args:?}");
    }

    let diagnostics_site = scaffold_site(&base, "diagnostics");
    write_file(
        &diagnostics_site.join("pages/bad.html"),
        "<div :bad=\"true\"></div>",
    );
    for args in [
        vec!["build", diagnostics_site.to_str().unwrap()],
        vec!["--json", "build", diagnostics_site.to_str().unwrap()],
        vec!["health", diagnostics_site.to_str().unwrap()],
    ] {
        let out = run(&base, &args);
        assert!(!out.status.success(), "{args:?}");
    }

    let out_escape = run(
        &base,
        &["build", site.to_str().unwrap(), "--out", "../outside"],
    );
    assert!(!out_escape.status.success());
    assert!(stderr(&out_escape).contains("outside the site root"));
}

#[test]
fn test_command_covers_created_matched_mismatch_and_errors() {
    let base = temp_dir("test-command");
    let components = base.join("components");
    write_file(
        &components.join("button/button.html"),
        "<button>Hi</button>",
    );
    write_file(
        &components.join("button/tests/default.test.json"),
        r#"{"props":{},"js":false}"#,
    );
    let dir = components.to_str().unwrap();

    assert!(run(&base, &["test", dir]).status.success());
    assert!(run(&base, &["--json", "test", dir]).status.success());

    write_file(
        &components.join("button/tests/default.snapshot.html"),
        "stale\n",
    );
    let mismatch = run(&base, &["test", dir]);
    assert!(!mismatch.status.success());
    let mismatch_json = run(&base, &["--json", "test", dir]);
    assert!(!mismatch_json.status.success());
    assert!(run(&base, &["test", dir, "--update"]).status.success());

    std::fs::remove_file(components.join("button/tests/default.snapshot.html")).unwrap();
    let verify = run(&base, &["test", dir, "--verify"]);
    assert!(!verify.status.success());

    write_file(
        &components.join("button/tests/default.test.json"),
        "{not json",
    );
    let broken = run(&base, &["test", dir]);
    assert!(!broken.status.success());

    let missing = run(&base, &["test", base.join("missing").to_str().unwrap()]);
    assert!(!missing.status.success());
}

#[test]
fn check_css_command_covers_repository_checks() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap();
    let help = run(repo, &["check", "--help"]);
    assert!(help.status.success());
    assert!(stdout(&help).contains("--css"));

    let out = run(repo, &["check", "--css"]);
    assert!(out.status.success(), "{}", stderr(&out));
    assert!(stdout(&out).contains("All CSS checks passed across"));

    let json = run(repo, &["--json", "check", "--css"]);
    assert!(json.status.success(), "{}", stderr(&json));
    assert!(stdout(&json).contains("\"ok\":true"));

    let base = temp_dir("check-css");
    let missing = run(&base, &["check", "--css"]);
    assert!(!missing.status.success());
}

#[test]
fn convert_command_covers_dry_run_write_and_errors() {
    let base = temp_dir("convert");
    let css = base.join("style.css");
    write_file(&css, ".x { color: #1A1C2E; }");
    let css_str = css.to_str().unwrap();

    assert!(!run(&base, &["convert", "colors"]).status.success());
    assert!(run(&base, &["convert", "colors", css_str]).status.success());
    assert!(
        run(&base, &["--json", "convert", "colors", css_str])
            .status
            .success()
    );
    assert!(
        run(&base, &["convert", "colors", "--write", css_str])
            .status
            .success()
    );
    assert!(std::fs::read_to_string(&css).unwrap().contains("oklch("));
    assert!(
        run(&base, &["convert", "colors", base.to_str().unwrap()])
            .status
            .success()
    );
    assert!(
        !run(
            &base,
            &[
                "convert",
                "colors",
                base.join("missing.css").to_str().unwrap(),
            ]
        )
        .status
        .success()
    );
}

#[test]
fn convert_directory_stdout_is_deterministic() {
    let base = temp_dir("convert-order");
    let dir = base.join("tree");
    write_file(&dir.join("zeta.css"), ".x { color: #1A1C2E; }");
    write_file(&dir.join("alpha.css"), ".x { color: #1A1C2E; }");
    write_file(&dir.join("sub/mid.css"), ".x { color: #1A1C2E; }");
    write_file(
        &dir.join("DESIGN.md"),
        "---\ncolors:\n  primary: '#1A1C2E'\n---\n",
    );
    write_file(&dir.join("plain.txt"), "nothing to convert");

    let dir_str = dir.to_str().unwrap();
    let first = run(&base, &["convert", "colors", dir_str]);
    let second = run(&base, &["convert", "colors", dir_str]);
    assert!(first.status.success(), "{}", stderr(&first));
    assert!(second.status.success(), "{}", stderr(&second));

    let expected = format!(
        "would convert {dir}/DESIGN.md\n\
         would convert {dir}/alpha.css\n\
         would convert {dir}/sub/mid.css\n\
         would convert {dir}/zeta.css\n\
         scanned 5 file(s), would convert 4 file(s) (dry run; use --write to apply)\n",
        dir = dir.display()
    );
    assert_eq!(stdout(&first), expected);
    assert_eq!(stdout(&second), expected);

    let _ = std::fs::remove_dir_all(&base);
}

fn registry_component(registry: &Path, version: &str) {
    write_file(
        &registry.join("manifest.json"),
        &format!(r#"{{"name":"button","version":"{version}"}}"#),
    );
    write_file(&registry.join("button.html"), "<button>Hi</button>");
}

#[test]
fn component_commands_cover_generate_package_add_clone_update_downgrade() {
    let base = temp_dir("components");
    let components = base.join("components");
    let components_str = components.to_str().unwrap();

    let generated = run(
        &base,
        &["component", "generate", "my-card", "--dir", components_str],
    );
    assert!(generated.status.success(), "{}", stderr(&generated));
    assert!(
        run(
            &base,
            &[
                "--json",
                "component",
                "generate",
                "other-card",
                "--dir",
                components_str,
                "--flat",
                "--ts",
                "--dry-run",
            ]
        )
        .status
        .success()
    );
    assert!(
        !run(
            &base,
            &["component", "generate", "my-card", "--dir", components_str]
        )
        .status
        .success()
    );
    assert!(
        !run(
            &base,
            &["component", "generate", "button", "--dir", components_str]
        )
        .status
        .success()
    );
    assert!(
        !run(
            &base,
            &[
                "component",
                "generate",
                "x-card",
                "--dir",
                components_str,
                "--island",
                "--no-js",
            ]
        )
        .status
        .success()
    );
    write_file(&base.join("blocker"), "x");
    let blocker = base.join("blocker");
    let blocker_str = blocker.to_str().unwrap();
    for args in [
        vec!["component", "generate", "x-card", "--dir", blocker_str],
        vec!["component", "add", "missing", "--dir", blocker_str],
        vec!["component", "clone", "missing", "--dir", blocker_str],
        vec![
            "component",
            "update",
            "button",
            "--dir",
            blocker_str,
            "--yes",
        ],
        vec![
            "component",
            "downgrade",
            "button",
            "--version",
            "1.0.0",
            "--dir",
            blocker_str,
            "--yes",
        ],
    ] {
        assert!(!run(&base, &args).status.success(), "{args:?}");
    }

    let package_dir = base.join("package-button");
    registry_component(&package_dir, "1.0.0");
    let package_str = package_dir.to_str().unwrap();
    assert!(
        run(&base, &["component", "package", package_str])
            .status
            .success()
    );
    assert!(
        run(
            &base,
            &["--json", "component", "package", package_str, "--dry-run"]
        )
        .status
        .success()
    );
    assert!(
        run(
            &base,
            &["component", "package", package_str, "--bump", "1.1.0",]
        )
        .status
        .success()
    );
    assert!(
        !run(
            &base,
            &["component", "package", package_str, "--bump", "1.1.0",]
        )
        .status
        .success()
    );
    assert!(
        !run(
            &base,
            &[
                "component",
                "package",
                base.join("missing").to_str().unwrap()
            ]
        )
        .status
        .success()
    );

    let registry = base.join("registry");
    registry_component(&registry, "1.0.0");
    let registry_str = registry.to_str().unwrap();
    assert!(
        run(&base, &["component", "package", registry_str])
            .status
            .success()
    );
    assert!(
        run(
            &base,
            &[
                "component",
                "add",
                registry_str,
                "--dir",
                components_str,
                "--dry-run",
            ]
        )
        .status
        .success()
    );
    assert!(
        run(
            &base,
            &["component", "add", registry_str, "--dir", components_str,]
        )
        .status
        .success()
    );
    assert!(
        !run(
            &base,
            &[
                "component",
                "add",
                registry_str,
                "--dir",
                components_str,
                "--as-name",
                "button/collides",
            ]
        )
        .status
        .success()
    );
    assert!(
        !run(
            &base,
            &[
                "component",
                "add",
                "missing-source",
                "--dir",
                components_str,
            ]
        )
        .status
        .success()
    );

    let clone_dir = base.join("cloned");
    let clone_dir_str = clone_dir.to_str().unwrap();
    let versioned = format!("{registry_str}/v1.0.0");
    assert!(
        run(
            &base,
            &[
                "component",
                "clone",
                &versioned,
                "--dir",
                clone_dir_str,
                "--as-name",
                "cloned-button",
            ]
        )
        .status
        .success()
    );
    assert!(
        !run(
            &base,
            &[
                "component",
                "clone",
                &versioned,
                "--dir",
                clone_dir_str,
                "--as-name",
                "cloned-button",
            ]
        )
        .status
        .success()
    );
    assert!(
        !run(
            &base,
            &[
                "component",
                "clone",
                "missing-source",
                "--dir",
                clone_dir_str,
            ]
        )
        .status
        .success()
    );

    registry_component(&registry, "2.0.0");
    assert!(
        run(&base, &["component", "package", registry_str])
            .status
            .success()
    );
    assert!(
        !run(
            &base,
            &["component", "update", "button", "--dir", components_str,]
        )
        .status
        .success()
    );
    assert!(
        !run(
            &base,
            &[
                "--json",
                "component",
                "update",
                "button",
                "--dir",
                components_str,
            ]
        )
        .status
        .success()
    );
    assert!(
        run(
            &base,
            &[
                "component",
                "update",
                "button",
                "--dir",
                components_str,
                "--dry-run",
            ]
        )
        .status
        .success()
    );
    assert!(
        !run(
            &base,
            &["component", "update", "--all", "--dir", components_str,]
        )
        .status
        .success()
    );
    assert!(
        run(
            &base,
            &[
                "component",
                "update",
                "button",
                "--dir",
                components_str,
                "--yes",
            ]
        )
        .status
        .success()
    );
    assert!(
        run(
            &base,
            &[
                "component",
                "update",
                "--all",
                "--dir",
                components_str,
                "--yes",
            ]
        )
        .status
        .success()
    );
    assert!(
        !run(
            &base,
            &[
                "component",
                "update",
                "button",
                "--all",
                "--dir",
                components_str,
                "--yes",
            ]
        )
        .status
        .success()
    );
    assert!(
        !run(
            &base,
            &["component", "update", "--dir", components_str, "--yes",]
        )
        .status
        .success()
    );
    assert!(
        run(
            &base,
            &[
                "component",
                "downgrade",
                "button",
                "--version",
                "1.0.0",
                "--dir",
                components_str,
                "--yes",
            ]
        )
        .status
        .success()
    );
    assert!(
        !run(
            &base,
            &[
                "component",
                "downgrade",
                "missing",
                "--version",
                "1.0.0",
                "--dir",
                components_str,
                "--yes",
            ]
        )
        .status
        .success()
    );
}

#[test]
fn server_commands_cover_bind_and_dispatch_errors() {
    let base = temp_dir("servers");
    let site = scaffold_site(&base, "site");
    let components = temp_dir("gallery-components");
    write_file(&components.join("button.html"), "<button>Hi</button>");

    assert!(
        !run(
            &base,
            &[
                "dev",
                base.join("missing-site").to_str().unwrap(),
                "--port",
                "0",
            ]
        )
        .status
        .success()
    );
    assert!(
        !run(
            &base,
            &["gallery", base.join("missing-components").to_str().unwrap(),]
        )
        .status
        .success()
    );

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port().to_string();
    let dev = run(&base, &["dev", site.to_str().unwrap(), "--port", &port]);
    assert!(!dev.status.success());
    assert!(stderr(&dev).contains("cannot bind"));

    let gallery = run(
        &base,
        &["gallery", components.to_str().unwrap(), "--port", &port],
    );
    assert!(!gallery.status.success());
    assert!(stderr(&gallery).contains("cannot bind"));
    drop(listener);
}

#[test]
fn rust_only_tsx_toolchain_runs_check_build_and_test_without_node_tools() {
    let base = temp_dir("rust-only-tsx");
    let empty_path = base.join("empty-path");
    std::fs::create_dir_all(&empty_path).unwrap();
    let site = base.join("site");
    std::fs::create_dir_all(&site).unwrap();
    write_file(&site.join("insular.json"), "{}");
    write_file(
        &site.join("components/data.json"),
        r#"{"initial":{"kind":"active","count":2},"variants":[{"kind":"idle"},{"kind":"active","count":2}]}"#,
    );
    write_file(
        &site.join("components/child.tsx"),
        r#"import { defineComponent } from "@insular/runtime";
export type Props = { label: string };
const render = ({ props }: { props: Props }) => <p>{props.label}</p>;
export const Child = defineComponent({ name: "child", transitions: {}, render });
export default Child;
"#,
    );
    write_file(
        &site.join("components/counter.tsx"),
        r#"import { defineComponent, state } from "@insular/runtime";
import Child from "./child.tsx";
import data from "./data.json";
export type Props = { label: string };
type State = { kind: "idle" } | { kind: "active"; count: number };
const counterState = state<State>()({ initial: data.initial, variants: data.variants });
const transitions = {
  increment: ({ state }: { state: State }) =>
    state.kind === "active"
      ? { kind: "active" as const, count: state.count + 1 }
      : { kind: "active" as const, count: 1 },
};
const render = ({ props, state }: { props: Props; state: State }) => (
  <section class="counter">
    <Child label={props.label} />
    <button salt={{ click: "increment" }}>{state.kind === "active" ? state.count : 0}</button>
  </section>
);
export const Counter = defineComponent({ name: "counter", state: counterState, transitions, render });
export default Counter;
"#,
    );
    write_file(
        &site.join("components/tests/counter/default.test.json"),
        r#"{"props":{"label":"Oi"},"js":false}"#,
    );
    write_file(
        &site.join("components/card/manifest.json"),
        r#"{"name":"card","version":"1.0.0"}"#,
    );
    write_file(
        &site.join("components/card/dist/v1.0.0/manifest.json"),
        r#"{"name":"card","version":"1.0.0","hash":"h","files":{"card.tsx":"h"}}"#,
    );
    write_file(
        &site.join("components/card/dist/v1.0.0/card.tsx"),
        r#"import { defineComponent, state } from "@insular/runtime";
export type Props = { title: string };
type CardState = { kind: "idle" };
const cardState = state<CardState>()({ initial: { kind: "idle" }, variants: [{ kind: "idle" }] });
const render = ({ props }: { props: Props }) => <article class="card"><h2>{props.title}</h2></article>;
export const Card = defineComponent<Props, CardState>({ name: "card", state: cardState, transitions: {}, render });
export default Card;
"#,
    );
    write_file(
        &site.join("pages/index.html"),
        "<link rel=\"insular-import\" href=\"../components/counter.tsx\">\n<counter :island=\"counter\" label=\"Oi\"></counter>\n<link rel=\"insular-import\" href=\"{{ components('card') }}\" />\n<card title=\"Hello\"></card>\n",
    );

    let site_str = site.to_str().unwrap();
    let checked = run_with_path(&base, &["check", site_str], &empty_path);
    assert!(checked.status.success(), "{}", stderr(&checked));

    let built = run_with_path(&base, &["build", site_str, "--out", "built"], &empty_path);
    assert!(built.status.success(), "{}", stderr(&built));
    let html = std::fs::read_to_string(site.join("built/index.html")).unwrap();
    assert!(html.contains("<h2>Hello</h2>"), "{html}");
    assert!(
        html.contains("<p data-insular-component=\"child\">Oi</p>"),
        "{html}"
    );
    assert!(html.contains("data-insular-island=\"counter\""), "{html}");
    assert!(site.join("built/tsx/counter.js").is_file());
    assert!(!site.join("built/tsx/card.js").exists());

    let components = site.join("components");
    let components_str = components.to_str().unwrap();
    let tested = run_with_path(&base, &["test", components_str], &empty_path);
    assert!(tested.status.success(), "{}", stderr(&tested));
    let snapshot =
        std::fs::read_to_string(components.join("tests/counter/default.snapshot.html")).unwrap();
    assert!(snapshot.contains(">2</button>"), "{snapshot}");
    let variant =
        std::fs::read_to_string(components.join("tests/counter/default.state-1.snapshot.html"))
            .unwrap();
    assert!(variant.contains(">0</button>"), "{variant}");
    let verified = run_with_path(&base, &["test", components_str, "--verify"], &empty_path);
    assert!(verified.status.success(), "{}", stderr(&verified));

    let bad = base.join("bad-import");
    std::fs::create_dir_all(&bad).unwrap();
    write_file(&bad.join("insular.json"), "{}");
    write_file(
        &bad.join("components/bad.tsx"),
        r#"import { defineComponent } from "@insular/runtime";
import lodash from "lodash";
const render = () => <p>{lodash}</p>;
export const Bad = defineComponent({ name: "bad", transitions: {}, render });
"#,
    );
    let failed = run_with_path(&base, &["check", bad.to_str().unwrap()], &empty_path);
    assert!(!failed.status.success());
    assert!(
        stderr(&failed).contains("bare package specifiers"),
        "{}",
        stderr(&failed)
    );

    write_file(
        &bad.join("components/bad.tsx"),
        r#"import { defineComponent } from "@insular/runtime";
import x from "./node_modules/pkg.ts";
const render = () => <p>{x}</p>;
export const Bad = defineComponent({ name: "bad", transitions: {}, render });
"#,
    );
    let failed = run_with_path(&base, &["check", bad.to_str().unwrap()], &empty_path);
    assert!(!failed.status.success());
    assert!(
        stderr(&failed).contains("node_modules"),
        "{}",
        stderr(&failed)
    );
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn types_sidecar_cli_check_build_test_and_package() {
    let base = temp_dir("sidecar-cli");
    let site = base.join("site");
    std::fs::create_dir_all(&site).unwrap();
    write_file(&site.join("insular.json"), r#"{"prop_check":"lenient"}"#);
    write_file(
        &site.join("components/type-tag.html"),
        "<span>{{ label }} {{ tone }}</span>",
    );
    write_file(
        &site.join("components/type-tag.types.ts"),
        "export type Props = { label: string; tone?: \"neutral\" | \"accent\" };\n",
    );
    write_file(
        &site.join("pages/index.html"),
        "<link rel=\"insular-import\" href=\"../components/type-tag.html\"><type-tag label=\"Novo\" tone=\"loud\"></type-tag>",
    );

    let bad_check = run(&base, &["--json", "check", site.to_str().unwrap()]);
    assert!(!bad_check.status.success());
    assert!(stdout(&bad_check).contains("must be one of neutral, accent"));

    write_file(
        &site.join("pages/index.html"),
        "<link rel=\"insular-import\" href=\"../components/type-tag.html\"><type-tag label=\"Novo\" tone=\"accent\"></type-tag>",
    );
    let ok_check = run(&base, &["check", site.to_str().unwrap()]);
    assert!(ok_check.status.success(), "{}", stderr(&ok_check));
    assert!(site.join("components/type-tag.d.html.ts").is_file());
    let declaration = std::fs::read_to_string(site.join("components/type-tag.d.html.ts")).unwrap();
    assert!(
        declaration.contains("import type { Props } from \"./type-tag.types\";"),
        "{declaration}"
    );

    let build = run(&base, &["build", site.to_str().unwrap()]);
    assert!(build.status.success(), "{}", stderr(&build));
    let html = std::fs::read_to_string(site.join("dist/index.html")).unwrap();
    assert!(html.contains("Novo accent"), "{html}");

    let components = base.join("components-test");
    write_file(
        &components.join("card.html"),
        "<article>{{ label }}</article>",
    );
    write_file(
        &components.join("card.types.ts"),
        "export type Props = { label: string };\n",
    );
    write_file(
        &components.join("tests/card/default.test.json"),
        r#"{"props":{"tone":"x"},"js":false}"#,
    );
    let failed_test = run(&base, &["test", components.to_str().unwrap()]);
    assert!(!failed_test.status.success());
    assert!(stderr(&failed_test).contains("prop validation failed"));
    assert!(stderr(&failed_test).contains("missing required prop `label`"));

    write_file(
        &components.join("card.types.ts"),
        "export type Props = string;\n",
    );
    let component_check = run(&base, &["check", components.to_str().unwrap()]);
    assert!(!component_check.status.success());
    assert!(stderr(&component_check).contains("must be an object type literal"));

    let package_dir = base.join("package-sidecar");
    write_file(
        &package_dir.join("manifest.json"),
        r#"{"name":"type-tag","version":"1.0.0"}"#,
    );
    write_file(&package_dir.join("type-tag.html"), "<span>Hi</span>");
    write_file(
        &package_dir.join("types.ts"),
        "export type Props = { label: string };\n",
    );
    let packaged = run(
        &base,
        &["component", "package", package_dir.to_str().unwrap()],
    );
    assert!(packaged.status.success(), "{}", stderr(&packaged));
    assert!(package_dir.join("dist/v1.0.0/types.ts").is_file());
    let manifest = std::fs::read_to_string(package_dir.join("dist/v1.0.0/manifest.json")).unwrap();
    assert!(manifest.contains("\"types.ts\""), "{manifest}");

    let clone_dir = base.join("clone-sidecar");
    let cloned = run(
        &base,
        &[
            "component",
            "clone",
            &format!("{}/v1.0.0", package_dir.display()),
            "--dir",
            clone_dir.to_str().unwrap(),
        ],
    );
    assert!(cloned.status.success(), "{}", stderr(&cloned));
    assert!(clone_dir.join("type-tag/types.ts").is_file());

    let installed = run(
        &base,
        &[
            "component",
            "add",
            package_dir.to_str().unwrap(),
            "--dir",
            clone_dir.to_str().unwrap(),
        ],
    );
    assert!(installed.status.success(), "{}", stderr(&installed));
    assert!(clone_dir.join("type-tag/dist/v1.0.0/types.ts").is_file());
}
