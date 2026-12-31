use std::collections::BTreeMap;

use super::*;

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
        html.contains(r#"<div data-insular-motion="{&quot;animate&quot;:{&quot;opacity&quot;:1,&quot;y&quot;:0},&quot;initial&quot;:{&quot;opacity&quot;:0,&quot;y&quot;:12},&quot;transition&quot;:{&quot;duration&quot;:0.3,&quot;easing&quot;:&quot;ease-out&quot;}}" style="opacity:0;transform:translateY(12px)" class="card">Hi</div>"#),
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

    let motion_files: Vec<_> = std::fs::read_dir(&report.out)
        .unwrap()
        .filter_map(Result::ok)
        .filter(|entry| entry.file_name().to_string_lossy().starts_with("motion-"))
        .collect();
    assert_eq!(motion_files.len(), 1);
    let bundle = std::fs::read_to_string(motion_files[0].path()).unwrap();
    assert!(bundle.contains("function mountMotion"), "{bundle}");
    assert!(!bundle.contains("function springAnimate"), "{bundle}");
    assert!(!bundle.contains("function bindMotionGestures"), "{bundle}");
    assert!(
        !bundle.contains("function installMotionExitHook"),
        "{bundle}"
    );

    let first_html = html.clone();
    let first_bundle = bundle.clone();
    site.build(&BuildOptions::default()).unwrap();
    assert_eq!(
        std::fs::read_to_string(report.out.join("index.html")).unwrap(),
        first_html
    );
    assert_eq!(
        std::fs::read_to_string(motion_files[0].path()).unwrap(),
        first_bundle
    );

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
        .filter(|name| name.starts_with("motion-"))
        .collect();
    bundles.sort();
    assert_eq!(bundles.len(), 2, "{bundles:?}");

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
        output.contains(r#"<div data-insular-motion="{&quot;animate&quot;:{&quot;opacity&quot;:1,&quot;y&quot;:0},&quot;exit&quot;:{&quot;opacity&quot;:0},&quot;initial&quot;:{&quot;opacity&quot;:0,&quot;y&quot;:12},&quot;transition&quot;:{&quot;damping&quot;:18,&quot;stiffness&quot;:120,&quot;type&quot;:&quot;spring&quot;},&quot;whileHover&quot;:{&quot;scale&quot;:1.05}}" style="opacity:0;transform:translateY(12px)" class="panel"><p>Hi</p></div>"#),
        "{output}"
    );
    assert!(
        output.contains(r#"<script type="module" src="/motion-"#),
        "{output}"
    );

    let motion_bundle = std::fs::read_dir(&report.out)
        .unwrap()
        .filter_map(Result::ok)
        .find(|entry| entry.file_name().to_string_lossy().starts_with("motion-"))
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
