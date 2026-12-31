use super::*;

const CHILD_TSX: &str = r#"import { defineComponent } from "@insular/runtime";
type Props = { label: string };
const render = ({ props }: { props: Props }) => (
  <p class="child" salt={{ click: "poke" }}>{props.label}</p>
);
export const Child = defineComponent({ name: "child", transitions: { poke: () => null }, render });
export default Child;
"#;

const RULE_HTML: &str = r#"<hr class="rule" data-tone="{{ tone }}" />"#;

fn parent_tsx() -> &'static str {
    r#"import { defineComponent, state } from "@insular/runtime";
import Child from "./child.tsx";
import Rule from "./nested/rule.html";
type Props = { label: string };
type S = { count: number };
const spec = state<S>()({ initial: { count: 0 }, variants: [{ count: 0 }] });
const render = ({ props, state }: { props: Props; state: S }) => (
  <section class="parent">
    <Child label={props.label} />
    <Rule tone={state.count > 0 ? "hot" : "cold"} />
    <span>{state.count}</span>
  </section>
);
export const Parent = defineComponent({
  name: "parent",
  state: spec,
  transitions: { poke: ({ state }: { state: S }) => ({ count: state.count + 1 }) },
  render,
});
export default Parent;
"#
}

#[test]
fn build_emits_client_child_modules_for_a_tsx_island() {
    let dir = make_temp();
    write_file(&dir, "components/child.tsx", CHILD_TSX);
    write_file(&dir, "components/nested/rule.html", RULE_HTML);
    write_file(&dir, "components/parent.tsx", parent_tsx());
    write_file(
        &dir,
        "pages/index.html",
        r#"<link rel="insular-import" href="../components/parent.tsx"><parent :island="parent" label="Hi"></parent>"#,
    );

    let site = Site::load(&dir).unwrap();
    assert!(site.check().is_empty(), "{:?}", site.check());
    let report = site.build(&BuildOptions::default()).unwrap();

    let output = std::fs::read_to_string(report.out.join("index.html")).unwrap();
    assert!(
        output.contains(
            r#"<p class="child" data-insular-salt-click="{&quot;a&quot;:[&quot;poke&quot;]}" data-insular-component="child">Hi</p>"#
        ),
        "{output}"
    );
    assert!(
        output.contains(r#"<hr class="rule" data-tone="cold" data-insular-component="rule">"#),
        "{output}"
    );
    assert!(
        output.contains(r#"data-insular-component="parent""#),
        "{output}"
    );

    assert!(!report.out.join("islands/parent.view.js").exists());
    let island = std::fs::read_to_string(report.out.join("islands/parent.js")).unwrap();
    assert!(
        island.contains("import { h } from \"./runtime.js\";"),
        "{island}"
    );
    assert!(
        island.contains("import Child from \"../tsx/child.js\";"),
        "{island}"
    );
    assert!(
        island.contains("import Rule from \"../tsx/nested/rule.html.js\";"),
        "{island}"
    );

    let compiled = std::fs::read_to_string(report.out.join("tsx/parent.js")).unwrap();
    assert!(
        compiled.contains("import Child from \"./child.js\";"),
        "{compiled}"
    );
    assert!(
        compiled.contains("import Rule from \"./nested/rule.html.js\";"),
        "{compiled}"
    );
    assert!(report.out.join("tsx/child.js").is_file());
    let rule = std::fs::read_to_string(report.out.join("tsx/nested/rule.html.js")).unwrap();
    assert!(rule.contains("name: \"rule\""), "{rule}");
    assert!(rule.contains("from \"../../islands/runtime.js\""), "{rule}");
    assert!(rule.contains("function view(model, send)"), "{rule}");

    // Explicit server state affects the nested HTML child props too.
    write_file(
        &dir,
        "pages/hot.html",
        r#"<link rel="insular-import" href="../components/parent.tsx"><parent :island="parent" label="Hot" state="{{ state }}"></parent>"#,
    );
    write_file(&dir, "pages/hot.json", r#"{"state":{"count":1}}"#);
    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();
    let hot = std::fs::read_to_string(report.out.join("hot/index.html")).unwrap();
    assert!(
        hot.contains(r#"<hr class="rule" data-tone="hot" data-insular-component="rule">"#),
        "{hot}"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn build_reports_an_unsupported_html_child_client_module() {
    let dir = make_temp();
    write_file(&dir, "components/child.tsx", CHILD_TSX);
    write_file(&dir, "components/broken.html", "<p>a</p><p>b</p>");
    write_file(
        &dir,
        "components/parent.tsx",
        r#"import Broken from "./broken.html";
const render = () => <div><Broken /></div>;
export const Parent = defineComponent({ name: "parent", transitions: {}, render });
"#,
    );
    write_file(
        &dir,
        "pages/index.html",
        r#"<link rel="insular-import" href="../components/parent.tsx"><parent></parent>"#,
    );
    let site = Site::load(&dir).unwrap();
    let error = site.build(&BuildOptions::default()).unwrap_err();
    let text = error.to_string();
    assert!(text.contains("single root"), "{text}");
    assert!(!dir.join("dist").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn tsx_plan_writes_and_reports_html_child_module_errors() {
    let dir = make_temp();
    write_file(&dir, "components/rule.html", RULE_HTML);
    write_file(
        &dir,
        "components/parent.tsx",
        r#"import Rule from "./rule.html";
const render = () => <div><Rule tone="a" /></div>;
export const Parent = defineComponent({ name: "parent", transitions: {}, render });
"#,
    );
    let out = dir.join("out");
    let imports = crate::site::tsx::ClientImports::discover(&dir.join("components"));
    let mut paths = BTreeSet::new();
    let mut diagnostics = Vec::new();
    let plan = super::tsx_components::plan_tsx_components(
        &dir,
        &out,
        &mut paths,
        &mut diagnostics,
        &imports,
    );
    assert_eq!(plan.html_modules.len(), 1);
    assert_eq!(plan.html_modules[0].0, "tsx/rule.html.js");

    // A collision on the generated module is reported.
    let mut diagnostics = Vec::new();
    let mut colliding = BTreeSet::from([out.join("tsx/rule.html.js")]);
    let _ = super::tsx_components::plan_tsx_components(
        &dir,
        &out,
        &mut colliding,
        &mut diagnostics,
        &imports,
    );
    assert!(
        diagnostics
            .iter()
            .any(|d| d.message.contains("output collision")),
        "{diagnostics:?}"
    );

    let html_only = super::tsx_components::TsxPlan {
        components: Vec::new(),
        html_modules: vec![(
            "nested/rule.html.js".to_string(),
            "export default 1;\n".to_string(),
        )],
    };
    let html_out = make_temp();
    super::tsx_components::write_tsx_components(&html_out, &html_only, &imports)
        .expect("html module write");
    assert_eq!(
        std::fs::read_to_string(html_out.join("nested/rule.html.js")).unwrap(),
        "export default 1;\n"
    );

    // Blocking a generated module parent directory reports create errors when
    // the top-level tsx directory itself is writable.
    let blocked_parent = make_temp();
    std::fs::create_dir_all(blocked_parent.join("tsx")).unwrap();
    std::fs::create_dir_all(blocked_parent.join("tsx")).unwrap();
    std::fs::write(blocked_parent.join("nested"), "file").unwrap();
    let error = super::tsx_components::write_tsx_components(&blocked_parent, &html_only, &imports)
        .expect_err("blocked module dir");
    assert!(error.to_string().contains("cannot create"), "{error}");

    // Blocking the generated module file reports write errors.
    let blocked_file = make_temp();
    std::fs::create_dir_all(blocked_file.join("nested/rule.html.js")).unwrap();
    let error = super::tsx_components::write_tsx_components(&blocked_file, &html_only, &imports)
        .expect_err("blocked module file");
    assert!(error.to_string().contains("cannot write"), "{error}");

    let empty = super::tsx_components::TsxPlan::default();
    super::tsx_components::write_tsx_components(&dir.join("empty"), &empty, &imports)
        .expect("empty plan");
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&html_out);
    let _ = std::fs::remove_dir_all(&blocked_parent);
    let _ = std::fs::remove_dir_all(&blocked_file);
}
