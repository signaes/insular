use std::collections::BTreeMap;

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
        island.contains("import { h } from \"./vdom.js\";"),
        "{island}"
    );
    assert!(
        island.contains("import { defineComponent, state } from \"./component.js\";"),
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
    assert!(rule.contains("from \"../../islands/vdom.js\""), "{rule}");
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
    super::tsx_components::write_tsx_components(
        &html_out,
        &html_only,
        &imports,
        insular_core::template::motion::MotionStyleMode::Stylesheet,
    )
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
    let error = super::tsx_components::write_tsx_components(
        &blocked_parent,
        &html_only,
        &imports,
        insular_core::template::motion::MotionStyleMode::Stylesheet,
    )
    .expect_err("blocked module dir");
    assert!(error.to_string().contains("cannot create"), "{error}");

    // Blocking the generated module file reports write errors.
    let blocked_file = make_temp();
    std::fs::create_dir_all(blocked_file.join("nested/rule.html.js")).unwrap();
    let error = super::tsx_components::write_tsx_components(
        &blocked_file,
        &html_only,
        &imports,
        insular_core::template::motion::MotionStyleMode::Stylesheet,
    )
    .expect_err("blocked module file");
    assert!(error.to_string().contains("cannot write"), "{error}");

    let empty = super::tsx_components::TsxPlan::default();
    super::tsx_components::write_tsx_components(
        &dir.join("empty"),
        &empty,
        &imports,
        insular_core::template::motion::MotionStyleMode::Stylesheet,
    )
    .expect("empty plan");
    let _ = std::fs::remove_dir_all(&dir);
    let _ = std::fs::remove_dir_all(&html_out);
    let _ = std::fs::remove_dir_all(&blocked_parent);
    let _ = std::fs::remove_dir_all(&blocked_file);
}

#[test]
fn build_emits_tree_shaken_motion_bundle_only_for_motion_pages() {
    let dir = make_temp();
    write_file(&dir, "insular.json", r#"{"layout":"base"}"#);
    write_file(
        &dir,
        "layouts/base.html",
        "<!DOCTYPE html><html><head></head><body><slot></slot></body></html>",
    );
    write_file(
        &dir,
        "pages/index.html",
        r#"<link rel="insular-import" href="insular:motion"><motion as="div" initial="{{ { opacity: 0, y: 12 } }}" animate="{{ { opacity: 1, y: 0 } }}" transition="{{ { duration: 0.3, easing: 'ease-out' } }}" class="card">Hi</motion>"#,
    );
    write_file(&dir, "pages/plain.html", "<p>Plain</p>");

    let site = Site::load(&dir).unwrap();
    assert!(site.check().is_empty(), "{:?}", site.check());
    let report = site.build(&BuildOptions::default()).unwrap();

    let html = std::fs::read_to_string(report.out.join("index.html")).unwrap();
    assert!(
        html.contains(r#"<div data-insular-motion="{&quot;animate&quot;:{&quot;opacity&quot;:1,&quot;y&quot;:0},&quot;initial&quot;:{&quot;opacity&quot;:0,&quot;y&quot;:12},&quot;transition&quot;:{&quot;duration&quot;:0.3,&quot;easing&quot;:&quot;ease-out&quot;}}" data-insular-motion-style="c3952f86f8247468" class="card">Hi</div>"#),
        "{html}"
    );
    assert!(!html.contains(r#" style="opacity"#), "{html}");
    assert!(
        html.contains(r#"<link rel="stylesheet" href="/motion-"#),
        "{html}"
    );
    assert!(html.contains("prefers-reduced-motion"), "{html}");
    assert!(html.contains("<noscript><style>"), "{html}");
    assert!(
        html.contains(r#"<script type="module" src="/motion-"#),
        "{html}"
    );

    let plain = std::fs::read_to_string(report.out.join("plain/index.html")).unwrap();
    assert!(!plain.contains("motion"), "{plain}");

    let motion_js: Vec<_> = std::fs::read_dir(&report.out)
        .unwrap()
        .filter_map(Result::ok)
        .filter(|entry| entry.file_name().to_string_lossy().ends_with(".js"))
        .filter(|entry| entry.file_name().to_string_lossy().starts_with("motion-"))
        .collect();
    let motion_css: Vec<_> = std::fs::read_dir(&report.out)
        .unwrap()
        .filter_map(Result::ok)
        .filter(|entry| entry.file_name().to_string_lossy().ends_with(".css"))
        .filter(|entry| entry.file_name().to_string_lossy().starts_with("motion-"))
        .collect();
    assert_eq!(motion_js.len(), 1);
    assert_eq!(motion_css.len(), 1);
    let bundle = std::fs::read_to_string(motion_js[0].path()).unwrap();
    assert!(bundle.contains("function mountMotion"), "{bundle}");
    assert!(!bundle.contains("function springAnimate"), "{bundle}");
    assert!(!bundle.contains("function bindMotionGestures"), "{bundle}");
    assert!(
        !bundle.contains("function installMotionExitHook"),
        "{bundle}"
    );
    let css = std::fs::read_to_string(motion_css[0].path()).unwrap();
    assert_eq!(
        css,
        r#"[data-insular-motion-style="c3952f86f8247468"]{opacity:0;transform:translateY(12px)}"#
    );

    let first_html = html.clone();
    let first_bundle = bundle.clone();
    site.build(&BuildOptions::default()).unwrap();
    assert_eq!(
        std::fs::read_to_string(report.out.join("index.html")).unwrap(),
        first_html
    );
    assert_eq!(
        std::fs::read_to_string(motion_js[0].path()).unwrap(),
        first_bundle
    );
    assert_eq!(std::fs::read_to_string(motion_css[0].path()).unwrap(), css);

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn build_splits_motion_bundles_by_feature_usage_and_shares_equal_usage() {
    let dir = make_temp();
    write_file(
        &dir,
        "pages/a.html",
        r#"<link rel="insular-import" href="insular:motion"><motion initial="{{ { opacity: 0 } }}" animate="{{ { opacity: 1 } }}">a</motion>"#,
    );
    write_file(
        &dir,
        "pages/b.html",
        r#"<link rel="insular-import" href="insular:motion"><motion initial="{{ { x: 2 } }}" animate="{{ { x: 0 } }}">b</motion>"#,
    );
    write_file(
        &dir,
        "pages/c.html",
        r#"<link rel="insular-import" href="insular:motion"><motion initial="{{ { opacity: 0 } }}" animate="{{ { opacity: 1 } }}" exit="{{ { opacity: 0 } }}" while-hover="{{ { scale: 1.1 } }}" transition="{{ { type: 'spring', stiffness: 120 } }}">c</motion>"#,
    );

    let site = Site::load(&dir).unwrap();
    assert!(site.check().is_empty(), "{:?}", site.check());
    let report = site.build(&BuildOptions::default()).unwrap();

    let mut bundles: Vec<String> = std::fs::read_dir(&report.out)
        .unwrap()
        .filter_map(Result::ok)
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.starts_with("motion-") && name.ends_with(".js"))
        .collect();
    bundles.sort();
    assert_eq!(bundles.len(), 2, "{bundles:?}");

    let mut stylesheets: Vec<String> = std::fs::read_dir(&report.out)
        .unwrap()
        .filter_map(Result::ok)
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.starts_with("motion-") && name.ends_with(".css"))
        .collect();
    stylesheets.sort();
    assert_eq!(stylesheets.len(), 2, "{stylesheets:?}");
    let css_contents: Vec<String> = stylesheets
        .iter()
        .map(|name| std::fs::read_to_string(report.out.join(name)).unwrap())
        .collect();
    assert!(
        css_contents.iter().any(|css| css.contains("opacity:0")),
        "{css_contents:?}"
    );
    assert!(
        css_contents
            .iter()
            .any(|css| css.contains("translateX(2px)")),
        "{css_contents:?}"
    );

    let a_html = std::fs::read_to_string(report.out.join("a/index.html")).unwrap();
    let b_html = std::fs::read_to_string(report.out.join("b/index.html")).unwrap();
    let c_html = std::fs::read_to_string(report.out.join("c/index.html")).unwrap();
    assert!(a_html.contains("/motion-"), "{a_html}");
    assert!(b_html.contains("/motion-"), "{b_html}");
    assert!(c_html.contains("/motion-"), "{c_html}");
    let find_src = |html: &str| {
        let start = html.find(r#"src="/motion-"#).unwrap() + 5;
        let rest = &html[start..];
        let end = rest.find('"').unwrap();
        rest[..end].to_string()
    };
    assert_eq!(find_src(&a_html), find_src(&b_html));
    assert_ne!(find_src(&a_html), find_src(&c_html));

    let c_bundle =
        std::fs::read_to_string(report.out.join(find_src(&c_html).trim_start_matches('/')))
            .unwrap();
    assert!(c_bundle.contains("function springAnimate"), "{c_bundle}");
    assert!(
        c_bundle.contains("function bindMotionGestures"),
        "{c_bundle}"
    );
    assert!(
        c_bundle.contains("function installMotionExitHook"),
        "{c_bundle}"
    );
    assert!(c_bundle.contains("installMotionExitHook();"), "{c_bundle}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn build_renders_tsx_motion_component_island_and_reports_manifest_usage() {
    let dir = make_temp();
    write_file(
        &dir,
        "components/motion-card.tsx",
        r##"import { defineComponent, Motion, state } from "@insular/runtime";
type Props = { label: string };
type CardState = { kind: "open" | "closed" };
const cardState = state<CardState>()({
  initial: { kind: "open" },
  variants: [{ kind: "open" }, { kind: "closed" }],
});
const transitions = {
  close: () => ({ state: { kind: "closed" as const }, effects: [] }),
};
const render = ({ props, state }: { props: Props; state: CardState }) => (
  <section class="motion-card">
    <button salt={{ click: "close" }}>Close</button>
    {state.kind === "open" ? (
      <Motion
        as="div"
        class="panel"
        initial={{ opacity: 0, y: 12 }}
        animate={{ opacity: 1, y: 0 }}
        exit={{ opacity: 0 }}
        whileHover={{ scale: 1.05 }}
        transition={{ type: "spring", stiffness: 120, damping: 18 }}
      >
        <p>{props.label}</p>
      </Motion>
    ) : null}
  </section>
);
export const MotionCard = defineComponent<Props, CardState>({
  name: "motion-card",
  state: cardState,
  transitions,
  render,
});
export default MotionCard;
"##,
    );
    write_file(
        &dir,
        "pages/index.html",
        r#"<link rel="insular-import" href="../components/motion-card.tsx"><motion-card :island="motion-card" label="Hi"></motion-card>"#,
    );

    let site = Site::load(&dir).unwrap();
    assert!(site.check().is_empty(), "{:?}", site.check());
    let report = site.build(&BuildOptions::default()).unwrap();

    let output = std::fs::read_to_string(report.out.join("index.html")).unwrap();
    assert!(
        output.contains(r#"<div data-insular-motion="{&quot;animate&quot;:{&quot;opacity&quot;:1,&quot;y&quot;:0},&quot;exit&quot;:{&quot;opacity&quot;:0},&quot;initial&quot;:{&quot;opacity&quot;:0,&quot;y&quot;:12},&quot;transition&quot;:{&quot;damping&quot;:18,&quot;stiffness&quot;:120,&quot;type&quot;:&quot;spring&quot;},&quot;whileHover&quot;:{&quot;scale&quot;:1.05}}" data-insular-motion-style="c3952f86f8247468" class="panel"><p>Hi</p></div>"#),
        "{output}"
    );
    assert!(
        output.contains(r#"<script type="module" src="/motion-"#),
        "{output}"
    );

    let motion_bundle = std::fs::read_dir(&report.out)
        .unwrap()
        .filter_map(Result::ok)
        .find(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            name.starts_with("motion-") && name.ends_with(".js")
        })
        .map(|entry| std::fs::read_to_string(entry.path()).unwrap())
        .unwrap();
    assert!(
        motion_bundle.contains("function springAnimate"),
        "{motion_bundle}"
    );
    assert!(
        motion_bundle.contains("function bindMotionGestures"),
        "{motion_bundle}"
    );
    assert!(
        motion_bundle.contains("function installMotionExitHook"),
        "{motion_bundle}"
    );

    let manifest = std::fs::read_to_string(report.out.join("tsx/components.json")).unwrap();
    assert!(
        manifest.contains(r#""motion":["gesture","presence","spring","tween"]"#),
        "{manifest}"
    );

    let component_js = std::fs::read_to_string(report.out.join("tsx/motion-card.js")).unwrap();
    assert!(component_js.contains("h(Motion"), "{component_js}");
    let template = std::fs::read_to_string(report.out.join("tsx/motion-card.html")).unwrap();
    assert!(template.contains("<motion"), "{template}");
    assert!(template.contains("href=\"insular:motion\""), "{template}");

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn motion_bundle_planning_reports_collisions_and_write_errors() {
    use crate::site::build::motion_bundles::{plan_motion_bundles, write_motion_bundles};

    let dir = make_temp();
    let out = dir.join("out");
    let mut usage = crate::site::motion_assets::MotionUsage::default();
    usage
        .features
        .insert(crate::site::motion_assets::MotionFeature::Tween);
    let name = crate::site::motion_assets::bundle_name(&usage);
    let mut output_paths = BTreeSet::new();
    output_paths.insert(out.join(&name));
    let mut diagnostics = Vec::new();
    let bundles = plan_motion_bundles(
        &out,
        &[
            crate::site::motion_assets::MotionUsage::default(),
            usage.clone(),
        ],
        true,
        &mut output_paths,
        &mut diagnostics,
    );
    assert!(
        diagnostics
            .iter()
            .any(|diagnostic| diagnostic.message.contains("output collision"))
    );
    assert!(bundles.is_empty());

    let blocked = dir.join("blocked");
    std::fs::create_dir_all(&blocked).unwrap();
    let mut map = BTreeMap::new();
    map.insert("hash".to_string(), (blocked, usage));
    let err = write_motion_bundles(&map).unwrap_err();
    assert!(err.to_string().contains("cannot write motion bundle"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn check_reports_deferred_motion_props_in_tsx_and_html() {
    let dir = make_temp();
    write_file(
        &dir,
        "pages/index.html",
        r#"<link rel="insular-import" href="insular:motion"><motion layout>Hi</motion>"#,
    );
    let site = Site::load(&dir).unwrap();
    let diagnostics = site.check();
    assert!(
        diagnostics
            .iter()
            .any(|diagnostic| diagnostic.message.contains("deferred motion slice")),
        "{diagnostics:?}"
    );
    let error = site.build(&BuildOptions::default()).unwrap_err();
    assert!(
        error.to_string().contains("deferred motion slice"),
        "{error}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn check_and_build_report_tsx_motion_analysis_errors() {
    let dir = make_temp();
    write_file(
        &dir,
        "components/bad.tsx",
        r#"import { defineComponent, Motion } from "@insular/runtime";
const render = () => <Motion drag>Hi</Motion>;
export const Bad = defineComponent({ name: "bad", transitions: {}, render });
"#,
    );
    write_file(&dir, "pages/index.html", "<p>hi</p>");

    let site = Site::load(&dir).unwrap();
    let diagnostics = site.check();
    assert!(
        diagnostics.iter().any(|diagnostic| {
            diagnostic.message.contains("deferred motion slice")
                && diagnostic.message.contains("bad.tsx")
        }),
        "{diagnostics:?}"
    );
    let error = site.build(&BuildOptions::default()).unwrap_err();
    assert!(
        error.to_string().contains("deferred motion slice"),
        "{error}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn check_reports_tsx_helper_module_boundary_errors() {
    let dir = make_temp();
    write_file(&dir, "insular.json", "{}");
    write_file(
        &dir,
        "components/helper.ts",
        "import lodash from \"lodash\";\nexport default lodash;\n",
    );
    write_file(
        &dir,
        "components/card.tsx",
        r#"import { defineComponent } from "@insular/runtime";
import helper from "./helper.ts";
const render = () => <p>{helper}</p>;
export const Card = defineComponent({ name: "card", transitions: {}, render });
"#,
    );
    let site = Site::load(&dir).unwrap();
    let diagnostics = site.check();
    assert!(
        diagnostics
            .iter()
            .any(|item| item.message.contains("must be a relative path")),
        "{diagnostics:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn tsx_island_view_codegen_failure_is_skipped_while_html_reports_it() {
    let dir = make_temp();
    write_file(&dir, "components/rule.html", RULE_HTML);
    write_file(
        &dir,
        "components/parent.tsx",
        r#"import Rule from "./rule.html";
const render = () => <Rule tone="hot" />;
export const Parent = defineComponent({ name: "parent", transitions: {}, render });
export default Parent;
"#,
    );
    write_file(
        &dir,
        "pages/index.html",
        r#"<link rel="insular-import" href="../components/parent.tsx"><parent :island="parent"></parent>"#,
    );
    let site = Site::load(&dir).unwrap();
    assert!(site.check().is_empty(), "{:?}", site.check());
    let report = site.build(&BuildOptions::default()).unwrap();
    assert!(!report.out.join("islands/parent.view.js").exists());
    let output = std::fs::read_to_string(report.out.join("index.html")).unwrap();
    assert!(
        output.contains(r#"data-tone="hot" data-insular-component="parent""#),
        "{output}"
    );
    let _ = std::fs::remove_dir_all(&dir);

    let html_dir = make_temp();
    write_file(&html_dir, "components/rule.html", RULE_HTML);
    write_file(
        &html_dir,
        "components/html-parent.html",
        r#"<link rel="insular-import" href="./rule.html"><rule tone="hot"></rule>"#,
    );
    write_file(
        &html_dir,
        "pages/index.html",
        r#"<link rel="insular-import" href="../components/html-parent.html"><html-parent :island="html-parent"></html-parent>"#,
    );
    let site = Site::load(&html_dir).unwrap();
    let error = site.build(&BuildOptions::default()).unwrap_err();
    let text = error.to_string();
    assert!(
        text.contains("cannot generate JS view for island `html-parent`"),
        "{text}"
    );
    let _ = std::fs::remove_dir_all(&html_dir);
}

#[test]
fn build_emits_svg_path_motion_bundle_and_deterministic_markup() {
    let dir = make_temp();
    write_file(
        &dir,
        "pages/index.html",
        r#"<link rel="insular-import" href="insular:motion"><svg viewBox="0 0 100 20"><motion as="path" d="M0 0 L100 0" stroke="currentColor" path-draw="{{ { from: 0, to: 1 } }}" transition="{{ { duration: 0.2 } }}"></motion></svg><motion as="circle" cx="5" cy="5" r="3" fill="red" path-follow="{{ { path: 'M0 0 L100 0', from: 0, to: 1 } }}"></motion>"#,
    );
    let site = Site::load(&dir).unwrap();
    assert!(site.check().is_empty(), "{:?}", site.check());
    let report = site.build(&BuildOptions::default()).unwrap();
    let html = std::fs::read_to_string(report.out.join("index.html")).unwrap();
    assert!(
        html.contains(r#"<path data-insular-motion="{&quot;pathDraw&quot;:{&quot;from&quot;:0,&quot;to&quot;:1},&quot;transition&quot;:{&quot;duration&quot;:0.2}}" data-insular-motion-style="64c5bfb55fc42d79" d="M0 0 L100 0" stroke="currentColor" data-insular-motion-draw="" pathLength="1" stroke-dasharray="1" stroke-dashoffset="1"></path>"#),
        "{html}"
    );
    assert!(
        html.contains(r#"<circle data-insular-motion="{&quot;pathFollow&quot;:{&quot;from&quot;:0,&quot;path&quot;:&quot;M0 0 L100 0&quot;,&quot;to&quot;:1}}" data-insular-motion-style="f3d24a2ded3dcc83" cx="5" cy="5" r="3" fill="red" data-insular-motion-follow=""></circle>"#),
        "{html}"
    );
    assert!(html.contains("data-insular-motion-draw"), "{html}");
    let bundle_path = std::fs::read_dir(&report.out)
        .unwrap()
        .filter_map(Result::ok)
        .find(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            name.starts_with("motion-") && name.ends_with(".js")
        })
        .map(|entry| entry.path())
        .unwrap();
    let bundle = std::fs::read_to_string(bundle_path).unwrap();
    assert!(bundle.contains("function mountMotionPath"), "{bundle}");
    assert!(!bundle.contains("function springAnimate"), "{bundle}");
    let first_html = html.clone();
    let first_bundle = bundle.clone();
    site.build(&BuildOptions::default()).unwrap();
    assert_eq!(
        std::fs::read_to_string(report.out.join("index.html")).unwrap(),
        first_html
    );
    assert_eq!(
        std::fs::read_to_string(
            std::fs::read_dir(&report.out)
                .unwrap()
                .filter_map(Result::ok)
                .map(|entry| entry.path())
                .find(|path| path.file_name().is_some_and(|name| {
                    let name = name.to_string_lossy();
                    name.starts_with("motion-") && name.ends_with(".js")
                }))
                .unwrap()
        )
        .unwrap(),
        first_bundle
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn build_renders_tsx_svg_path_motion_island_and_reports_manifest_usage() {
    let dir = make_temp();
    write_file(
        &dir,
        "components/path-motion.tsx",
        r##"import { defineComponent, Motion } from "@insular/runtime";
const render = () => (
  <svg viewBox="0 0 100 20">
    <Motion
      as="path"
      d="M0 0 L100 0"
      stroke="currentColor"
      pathDraw={{ from: 0, to: 1 }}
      pathFollow={{ path: "M0 0 L100 0", from: 0, to: 1 }}
      transition={{ duration: 0.2 }}
    />
  </svg>
);
export const PathMotion = defineComponent({ name: "path-motion", transitions: {}, render });
export default PathMotion;
"##,
    );
    write_file(
        &dir,
        "pages/index.html",
        r#"<link rel="insular-import" href="../components/path-motion.tsx"><path-motion :island="path-motion"></path-motion>"#,
    );
    let site = Site::load(&dir).unwrap();
    assert!(site.check().is_empty(), "{:?}", site.check());
    let report = site.build(&BuildOptions::default()).unwrap();
    let output = std::fs::read_to_string(report.out.join("index.html")).unwrap();
    assert!(
        output.contains(r#"data-insular-motion-style="927556da29c8f304""#),
        "{output}"
    );
    assert!(!output.contains(r#" style="opacity"#), "{output}");
    assert!(output.contains("data-insular-motion-draw"), "{output}");
    assert!(output.contains("data-insular-motion-follow"), "{output}");
    let manifest = std::fs::read_to_string(report.out.join("tsx/components.json")).unwrap();
    assert!(
        manifest.contains(r#""motion":["path","tween"]"#),
        "{manifest}"
    );
    let component_js = std::fs::read_to_string(report.out.join("tsx/path-motion.js")).unwrap();
    assert!(component_js.contains("h(Motion"), "{component_js}");
    assert!(component_js.contains("pathDraw"), "{component_js}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn inject_head_start_places_links_before_author_styles_or_prepends() {
    assert_eq!(
        super::page::inject_head_start(
            "<html><head lang=\"en\"><link href=\"/site.css\"></head></html>",
            "MOTION"
        ),
        "<html><head lang=\"en\">MOTION<link href=\"/site.css\"></head></html>"
    );
    assert_eq!(
        super::page::inject_head_start("<p>x</p></head>", "MOTION"),
        "<p>x</p>MOTION</head>"
    );
    assert_eq!(
        super::page::inject_head_start("<p>x</p>", "MOTION"),
        "MOTION<p>x</p>"
    );
    assert_eq!(
        super::page::inject_head_start("<headx></headx>", "MOTION"),
        "MOTION<headx></headx>"
    );
}

#[test]
fn build_uses_inline_motion_style_mode_when_configured() {
    let dir = make_temp();
    write_file(&dir, "insular.json", r#"{"motion":{"styles":"inline"}}"#);
    write_file(
        &dir,
        "pages/index.html",
        r#"<link rel="insular-import" href="insular:motion"><motion initial="{{ { opacity: 0, y: 12 } }}" animate="{{ { opacity: 1, y: 0 } }}" class="card">Hi</motion>"#,
    );
    let site = Site::load(&dir).unwrap();
    assert!(site.check().is_empty(), "{:?}", site.check());
    let report = site.build(&BuildOptions::default()).unwrap();
    let html = std::fs::read_to_string(report.out.join("index.html")).unwrap();
    assert!(
        html.contains(r#"style="opacity:0;transform:translateY(12px)" class="card""#),
        "{html}"
    );
    assert!(!html.contains("data-insular-motion-style"), "{html}");
    assert!(
        !std::fs::read_dir(&report.out)
            .unwrap()
            .filter_map(Result::ok)
            .any(|entry| entry.file_name().to_string_lossy().ends_with(".css")),
        "{html}"
    );
    assert!(html.contains("prefers-reduced-motion"), "{html}");
    assert!(
        html.contains(r#"<script type="module" src="/motion-"#),
        "{html}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn build_places_motion_stylesheet_before_author_stylesheets() {
    let dir = make_temp();
    write_file(&dir, "insular.json", r#"{"layout":"base"}"#);
    write_file(&dir, "static/site.css", "body { color: red; }");
    write_file(
        &dir,
        "layouts/base.html",
        r#"<!DOCTYPE html><html><head><link rel="stylesheet" href="{{ static('site.css') }}"></head><body><slot></slot></body></html>"#,
    );
    write_file(
        &dir,
        "pages/index.html",
        r#"<link rel="insular-import" href="insular:motion"><motion initial="{{ { opacity: 0 } }}" animate="{{ { opacity: 1 } }}">Hi</motion>"#,
    );
    let site = Site::load(&dir).unwrap();
    assert!(site.check().is_empty(), "{:?}", site.check());
    let report = site.build(&BuildOptions::default()).unwrap();
    let html = std::fs::read_to_string(report.out.join("index.html")).unwrap();
    let motion_link = html.find("/motion-").expect("motion stylesheet link");
    let author_link = html.find("site.").expect("static stylesheet link");
    assert!(motion_link < author_link, "{html}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn motion_style_bundle_planning_reports_collisions_and_write_errors() {
    use crate::site::build::motion_bundles::{
        plan_motion_style_bundles, write_motion_style_bundles,
    };
    use crate::site::motion_assets::{collect_styles_from_nodes, styles_name};

    let dir = make_temp();
    let out = dir.join("out");
    let styles =
        collect_styles_from_nodes(&[mrk::Node::Element(mrk::el("div").append_attrs(vec![
            mrk::attr("data-insular-motion").value(r#"{"initial":{"opacity":0}}"#),
            mrk::attr("data-insular-motion-style").value("x"),
        ]))]);
    let name = styles_name(&styles);
    let mut output_paths = BTreeSet::from([out.join(&name)]);
    let mut diagnostics = Vec::new();
    let bundles = plan_motion_style_bundles(
        &out,
        &[
            crate::site::motion_assets::MotionStyles::default(),
            styles.clone(),
        ],
        &mut output_paths,
        &mut diagnostics,
    );
    assert!(bundles.is_empty());
    assert!(
        diagnostics
            .iter()
            .any(|diagnostic| diagnostic.message.contains("output collision")),
        "{diagnostics:?}"
    );

    let blocked = dir.join("blocked");
    std::fs::create_dir_all(&blocked).unwrap();
    let mut map = BTreeMap::new();
    map.insert("hash".to_string(), (blocked, styles));
    let err = write_motion_style_bundles(&map).unwrap_err();
    assert!(err.to_string().contains("cannot write motion stylesheet"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn build_injects_inline_motion_mode_into_tsx_client_modules() {
    let dir = make_temp();
    write_file(&dir, "insular.json", r#"{"motion":{"styles":"inline"}}"#);
    write_file(
        &dir,
        "components/badge.tsx",
        r##"import { defineComponent, Motion } from "@insular/runtime";
const render = () => (
  <section class="badge"><Motion initial={{ opacity: 0 }} animate={{ opacity: 1 }}>Hi</Motion></section>
);
export const Badge = defineComponent({ name: "badge", transitions: {}, render });
export default Badge;
"##,
    );
    write_file(
        &dir,
        "pages/index.html",
        r#"<link rel="insular-import" href="../components/badge.tsx"><badge :island="badge"></badge>"#,
    );
    let site = Site::load(&dir).unwrap();
    assert!(site.check().is_empty(), "{:?}", site.check());
    let report = site.build(&BuildOptions::default()).unwrap();
    let html = std::fs::read_to_string(report.out.join("index.html")).unwrap();
    assert!(html.contains(r#"style="opacity:0""#), "{html}");
    assert!(!html.contains("data-insular-motion-style"), "{html}");
    let component_js = std::fs::read_to_string(report.out.join("tsx/badge.js")).unwrap();
    assert!(
        component_js.contains(r#"setMotionStyleMode("inline")"#),
        "{component_js}"
    );
    let island_js = std::fs::read_to_string(report.out.join("islands/badge.js")).unwrap();
    assert!(
        island_js.contains(r#"setMotionStyleMode("inline")"#),
        "{island_js}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn generate_view_passes_inline_mode_for_html_islands() {
    let dir = make_temp();
    write_file(&dir, "insular.json", r#"{"motion":{"styles":"inline"}}"#);
    write_file(
        &dir,
        "components/badge.html",
        r#"<link rel="insular-import" href="insular:motion"><section><motion initial="{{ { opacity: 0 } }}">Hi</motion></section>"#,
    );
    write_file(
        &dir,
        "pages/index.html",
        r#"<link rel="insular-import" href="../components/badge.html"><badge :island="badge"></badge>"#,
    );
    let site = Site::load(&dir).unwrap();
    let report = site.build(&BuildOptions::default()).unwrap();
    let view = std::fs::read_to_string(report.out.join("islands/badge.view.js")).unwrap();
    assert!(view.contains(r#", "inline")"#), "{view}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn build_propagates_tsx_output_write_errors() {
    let dir = make_temp();
    write_file(
        &dir,
        "components/badge.tsx",
        r##"import { defineComponent } from "@insular/runtime";
const render = () => <span>Hi</span>;
export const Badge = defineComponent({ name: "badge", transitions: {}, render });
export default Badge;
"##,
    );
    write_file(&dir, "pages/index.html", "<p>Hi</p>");
    write_file(&dir, "dist/tsx", "blocking file");
    let site = Site::load(&dir).unwrap();
    let options = BuildOptions {
        clean: false,
        ..Default::default()
    };
    let err = site.build(&options).unwrap_err();
    assert!(
        err.to_string().contains("cannot create tsx output"),
        "{err}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
