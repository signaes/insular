use std::collections::BTreeMap;
use std::path::Path;

use insular_core::Value;

use super::{TsxError, compile_components, lower_template, lower_tsx, write_authoring_types};

fn component(render: &str) -> String {
    format!(
        "{render}\nexport const A = defineComponent({{ name: \"a\", transitions: {{}}, render }});"
    )
}

const MOTION_SOURCE: &str = r#"
import { defineComponent, Motion } from "@insular/runtime";
type Props = { label: string };
const render = ({ props }: { props: Props }) => (
  <Motion
    as="div"
    initial={{ opacity: 0, y: 12 }}
    animate={{ opacity: 1, y: 0 }}
    transition={{ duration: 0.3, easing: "ease-out" }}
    whileHover={{ scale: 1.1 }}
    whileTap={{ scale: 0.9 }}
    class="card"
    style="color: red"
  >
    <p>{props.label}</p>
  </Motion>
);
export const A = defineComponent({ name: "a", transitions: {}, render });
"#;

#[test]
fn lowers_motion_import_to_builtin_template_markup() {
    let template = lower_template(
        &component(
            r#"import { Motion } from "@insular/runtime";
const render = () => (
  <Motion as="div" initial={{ opacity: 0, y: 12 }} animate={{ opacity: 1, y: 0 }} transition={{ duration: 0.3, easing: "ease-out" }} whileHover={{ scale: 1.1 }} whileTap={{ scale: 0.9 }} class="card" style="color: red">
    <p>Hi</p>
  </Motion>
);"#,
        ),
        Path::new("components/a.tsx"),
    )
    .expect("motion template should lower");

    assert!(
        template.contains(r#"<link rel="insular-import" href="insular:motion" as="motion" />"#),
        "{template}"
    );
    assert!(template.contains("<motion as=\"div\""), "{template}");
    assert!(
        template.contains("whileHover=\"{{ { 'scale': 1.1 } }}\""),
        "{template}"
    );
    assert!(template.contains("class=\"card\""), "{template}");
    assert!(template.contains("style=\"color: red\""), "{template}");
    assert!(template.contains("<p>Hi</p>"), "{template}");

    let analyzed =
        insular_core::template::analyze::analyze(&template, Path::new("components/a.html"))
            .expect("lowered motion template should analyze");
    let output = insular_core::template::render::render(
        &analyzed,
        &BTreeMap::new(),
        &insular_core::template::ast::AnalyzedSlots::default(),
    );
    assert_eq!(
        output.trim(),
        r#"<div data-insular-motion="{&quot;animate&quot;:{&quot;opacity&quot;:1,&quot;y&quot;:0},&quot;initial&quot;:{&quot;opacity&quot;:0,&quot;y&quot;:12},&quot;transition&quot;:{&quot;duration&quot;:0.3,&quot;easing&quot;:&quot;ease-out&quot;},&quot;whileHover&quot;:{&quot;scale&quot;:1.1},&quot;whileTap&quot;:{&quot;scale&quot;:0.9}}" data-insular-motion-style="c3952f86f8247468" style="color: red" class="card"><p>Hi</p></div>"#
    );
}

#[test]
fn lowers_motion_source_to_client_h_calls_and_alias_imports() {
    let js = lower_tsx(MOTION_SOURCE, Path::new("components/a.tsx")).expect("lower tsx");
    assert!(js.contains("from \"@insular/runtime\""), "{js}");
    assert!(js.contains("Motion"), "{js}");
    assert!(js.contains("h(Motion"), "{js}");
    assert!(js.contains("initial: {"), "{js}");

    let aliased = lower_template(
        &component(
            r#"import { Motion as Fade } from "@insular/runtime";
const render = () => <Fade as="span">Hi</Fade>;"#,
        ),
        Path::new("components/a.tsx"),
    )
    .expect("aliased Motion should lower");
    assert!(
        aliased.contains("<motion as=\"span\">Hi</motion>"),
        "{aliased}"
    );
    assert!(aliased.contains("href=\"insular:motion\""), "{aliased}");
}

#[test]
fn lowers_motion_with_variant_names_and_top_level_props() {
    let template = lower_template(
        &component(
            r#"import { Motion } from "@insular/runtime";
const render = ({ props }: any) => (
  <Motion variants={{ hidden: { opacity: 0 }, shown: { opacity: 1 } }} initial="hidden" animate={props.open ? "shown" : "hidden"} transition={props.transition}>
    {props.label}
  </Motion>
);"#,
        ),
        Path::new("components/a.tsx"),
    )
    .expect("variant motion should lower");
    assert!(template.contains("variants=\"{{ {"), "{template}");
    assert!(template.contains("initial=\"hidden\""), "{template}");
    assert!(
        template.contains("animate=\"{{ (open ? 'shown' : 'hidden') }}\""),
        "{template}"
    );
    assert!(
        template.contains("transition=\"{{ transition }}\""),
        "{template}"
    );
}

#[test]
fn motion_import_edge_forms_lower_without_noise() {
    let template = lower_template(
        &component(
            r#"import "@insular/runtime";
import Runtime from "@insular/runtime";
import { "Motion" as M } from "@insular/runtime";
const render = () => <M as="span">Hi</M>;"#,
        ),
        Path::new("components/a.tsx"),
    )
    .expect("edge imports should lower");
    assert!(
        template.contains("<motion as=\"span\">Hi</motion>"),
        "{template}"
    );
    assert!(
        template.contains("<link rel=\"insular-import\" href=\"insular:motion\" as=\"motion\" />"),
        "{template}"
    );
}

#[test]
fn authoring_types_declare_motion_component_and_props() {
    let dir = std::env::temp_dir().join(format!(
        "insular-motion-authoring-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    write_authoring_types(&dir).unwrap();
    let types = std::fs::read_to_string(dir.join(".insular/runtime.d.ts")).unwrap();
    assert!(types.contains("export const Motion"), "{types}");
    assert!(types.contains("export interface MotionProps"), "{types}");
    assert!(types.contains("export interface MotionPathDraw"), "{types}");
    assert!(
        types.contains("export interface MotionPathFollow"),
        "{types}"
    );
    assert!(types.contains("whileHover"), "{types}");
    assert!(types.contains("stiffness"), "{types}");
    assert!(types.contains("pathDraw"), "{types}");
    assert!(types.contains("pathFollow"), "{types}");
    assert!(types.contains("pathMorph"), "{types}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn motion_source_lowers_without_a_props_annotation() {
    let template = lower_template(
        &component(
            r#"import { Motion } from "@insular/runtime";
const render = () => <Motion initial={{ opacity: 0 }}>Hi</Motion>;"#,
        ),
        Path::new("components/a.tsx"),
    )
    .expect("minimal motion should lower");
    assert!(
        template.contains("initial=\"{{ { 'opacity': 0 } }}\""),
        "{template}"
    );
    let props = BTreeMap::from([("state".to_string(), Value::Map(BTreeMap::new()))]);
    let analyzed =
        insular_core::template::analyze::analyze(&template, Path::new("components/a.html"))
            .unwrap();
    let rendered = insular_core::template::render::render(
        &analyzed,
        &props,
        &insular_core::template::ast::AnalyzedSlots::default(),
    );
    assert!(
        rendered.contains("data-insular-motion-style=\"9e40c58ddc60b42c\""),
        "{rendered}"
    );
    assert!(!rendered.contains(r#" style="opacity"#), "{rendered}");
}

#[test]
fn compile_components_propagates_motion_template_diagnostics() {
    let cases = [
        (
            "deferred",
            "<Motion drag>Hi</Motion>",
            "deferred motion slice",
        ),
        (
            "unsupported",
            "<Motion as=\"a\" href=\"/x\">Hi</Motion>",
            "motion component does not support attribute `href`",
        ),
        (
            "path-shape",
            "<Motion pathDraw={{ from: 0 }}>Hi</Motion>",
            "requires a static SVG shape",
        ),
        (
            "path-data",
            "<Motion pathFollow={{ path: \"bad\" }}>Hi</Motion>",
            "requires valid SVG path data",
        ),
        (
            "path-morph",
            "<Motion pathMorph={{ opacity: 0 }}>Hi</Motion>",
            "deferred motion slice",
        ),
        (
            "svg-attr",
            "<Motion as=\"div\" d=\"M0 0\">Hi</Motion>",
            "requires an SVG `as` target",
        ),
    ];

    for (name, markup, expected) in cases {
        let dir = std::env::temp_dir().join(format!(
            "insular-motion-pipeline-{name}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|duration| duration.as_nanos())
                .unwrap_or(0)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let source = format!(
            "import {{ defineComponent, Motion }} from \"@insular/runtime\";\nconst render = () => ({markup});\nexport const Bad = defineComponent({{ name: \"bad\", transitions: {{}}, render }});\n"
        );
        std::fs::write(dir.join("bad.tsx"), source).unwrap();

        let error = compile_components(&dir).expect_err("analysis error should propagate");
        let TsxError::Template(message) = error else {
            panic!("{name}: expected template error, got {error:?}");
        };
        assert!(message.contains(expected), "{name}: {message}");
        assert!(message.contains("bad.tsx:"), "{name}: {message}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn lowers_svg_motion_path_presets_with_server_and_client_parity() {
    let template = lower_template(
        &component(
            r#"import { Motion } from "@insular/runtime";
const render = () => (
  <svg viewBox="0 0 100 100">
    <Motion as="path" d="M0 0 L100 0" stroke="currentColor" pathDraw={{ from: 0.25, to: 0.75 }} initial={{ opacity: 0 }} transition={{ duration: 0.2 }} />
    <Motion as="circle" cx="5" cy="5" r="3" pathFollow={{ path: "M0 0 L100 0", from: 0.5 }} />
  </svg>
);"#,
        ),
        Path::new("components/svg-motion.tsx"),
    )
    .expect("SVG motion template should lower");
    assert!(template.contains("pathDraw=\"{{ {"), "{template}");
    assert!(template.contains("pathFollow=\"{{ {"), "{template}");

    let analyzed = insular_core::template::analyze::analyze(
        &template,
        Path::new("components/svg-motion.html"),
    )
    .expect("lowered SVG motion should analyze");
    let output = insular_core::template::render::render(
        &analyzed,
        &BTreeMap::new(),
        &insular_core::template::ast::AnalyzedSlots::default(),
    );
    assert!(
        output.contains(r#"data-insular-motion-style="a2519a46dcb71220""#),
        "{output}"
    );
    assert!(
        output.contains(r#"data-insular-motion-draw="""#),
        "{output}"
    );
    assert!(output.contains(r#"pathLength="1""#), "{output}");
    assert!(output.contains(r#"stroke-dashoffset="0.75""#), "{output}");
    assert!(
        output.contains(r#"data-insular-motion-style="9e640aded203be1c""#),
        "{output}"
    );
    assert!(!output.contains(r#" style="opacity"#), "{output}");
    assert!(
        output.contains(r#"data-insular-motion-follow="""#),
        "{output}"
    );

    let js = lower_tsx(
        &component(
            r#"import { Motion } from "@insular/runtime";
const render = () => <Motion as="path" pathDraw={{ from: 0, to: 1 }} d="M0 0" />;"#,
        ),
        Path::new("components/svg-motion.tsx"),
    )
    .expect("SVG motion client code should lower");
    assert!(js.contains("h(Motion"), "{js}");
    assert!(js.contains("pathDraw"), "{js}");
}
