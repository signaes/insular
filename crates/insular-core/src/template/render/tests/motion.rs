//! Tests for the built-in motion component and SSR motion helpers.

use std::collections::BTreeMap;

use crate::Value;
use crate::template::ast::{AnalyzedSlots, Node};
use crate::template::motion::{
    MotionStyleMode, canonical_prop_name, config_json, extract_config, format_number,
    initial_style, is_deferred_prop, is_valid_motion_tag, motion_declarations, motion_style,
    motion_style_id, render_element_with_mode, resolve_values, style_string, target_tag,
};

use super::super::render;
use super::make_temp;

fn analyze_page(dir: &std::path::Path, page: &str) -> crate::template::ast::Template {
    crate::template::analyze::analyze(page, &dir.join("page.html")).unwrap()
}

fn map(entries: &[(&str, Value)]) -> BTreeMap<String, Value> {
    entries
        .iter()
        .map(|(key, value)| ((*key).to_string(), value.clone()))
        .collect()
}

fn numbers(entries: &[(&str, f64)]) -> BTreeMap<String, Value> {
    entries
        .iter()
        .map(|(key, value)| {
            let value = if value.fract() == 0.0 {
                Value::Int(*value as i64)
            } else {
                Value::Float(*value)
            };
            ((*key).to_string(), value)
        })
        .collect()
}

#[test]
fn motion_prop_names_normalize_html_and_tsx_spellings() {
    assert_eq!(canonical_prop_name("initial"), Some("initial"));
    assert_eq!(canonical_prop_name("animate"), Some("animate"));
    assert_eq!(canonical_prop_name("exit"), Some("exit"));
    assert_eq!(canonical_prop_name("variants"), Some("variants"));
    assert_eq!(canonical_prop_name("transition"), Some("transition"));
    assert_eq!(canonical_prop_name("whileHover"), Some("whileHover"));
    assert_eq!(canonical_prop_name("while_hover"), Some("whileHover"));
    assert_eq!(canonical_prop_name("while-hover"), Some("whileHover"));
    assert_eq!(canonical_prop_name("whileTap"), Some("whileTap"));
    assert_eq!(canonical_prop_name("while_tap"), Some("whileTap"));
    assert_eq!(canonical_prop_name("whileFocus"), Some("whileFocus"));
    assert_eq!(canonical_prop_name("while_focus"), Some("whileFocus"));
    assert_eq!(canonical_prop_name("whileDrag"), Some("whileDrag"));
    assert_eq!(canonical_prop_name("drag"), Some("drag"));
    assert_eq!(canonical_prop_name("layout"), Some("layout"));
    assert_eq!(canonical_prop_name("scroll"), Some("scroll"));
    assert_eq!(canonical_prop_name("class"), None);

    for prop in ["while_drag", "drag", "layout", "scroll"] {
        assert!(is_deferred_prop(prop), "{prop}");
    }
    assert!(!is_deferred_prop("while_hover"));
    assert!(!is_deferred_prop("initial"));
}

#[test]
fn extract_config_keeps_known_props_and_omits_null_false() {
    let props = map(&[
        ("initial", Value::Map(numbers(&[("opacity", 0.0)]))),
        ("animate", Value::Map(numbers(&[("opacity", 1.0)]))),
        ("exit", Value::Bool(false)),
        ("variants", Value::Null),
        ("transition", Value::Map(numbers(&[("duration", 0.3)]))),
        ("while_hover", Value::Map(numbers(&[("scale", 1.1)]))),
        ("as", Value::from("span")),
        ("class", Value::from("card")),
    ]);
    let config = extract_config(&props);
    assert_eq!(
        config.keys().cloned().collect::<Vec<_>>(),
        vec!["animate", "initial", "transition", "whileHover"]
    );
    assert_eq!(
        config_json(&config),
        r#"{"animate":{"opacity":1},"initial":{"opacity":0},"transition":{"duration":0.3},"whileHover":{"scale":1.1}}"#
    );

    let empty = extract_config(&BTreeMap::from([
        ("initial".to_string(), Value::Bool(false)),
        ("exit".to_string(), Value::Null),
    ]));
    assert!(empty.is_empty());
}

#[test]
fn target_tag_accepts_safe_tags_and_falls_back_to_div() {
    for (raw, expected) in [
        ("div", "div"),
        ("span", "span"),
        ("my-card", "my-card"),
        ("  BUTTON  ", "button"),
        ("script", "div"),
        ("style", "div"),
        ("template", "div"),
        ("", "div"),
        ("1div", "div"),
        ("div span", "div"),
        ("div_x", "div"),
    ] {
        let props = map(&[("as", Value::from(raw))]);
        assert_eq!(target_tag(&props), expected, "{raw}");
    }
    assert_eq!(target_tag(&map(&[("as", Value::Int(3))])), "div");
    assert_eq!(target_tag(&BTreeMap::new()), "div");
    assert!(!is_valid_motion_tag("Script"));
    assert!(!is_valid_motion_tag(""));
    assert!(!is_valid_motion_tag("div span"));
}

#[test]
fn initial_style_resolves_variants_and_formats_numbers() {
    let config = map(&[
        (
            "variants",
            Value::Map(BTreeMap::from([(
                "hidden".to_string(),
                Value::Map(numbers(&[("opacity", 0.0), ("y", 12.0)])),
            )])),
        ),
        ("initial", Value::from("hidden")),
    ]);
    assert_eq!(
        initial_style(&config).as_deref(),
        Some("opacity:0;transform:translateY(12px)")
    );

    let direct = map(&[("initial", Value::Map(numbers(&[("opacity", 0.5)])))]);
    assert_eq!(initial_style(&direct).as_deref(), Some("opacity:0.5"));
    assert_eq!(initial_style(&map(&[("animate", Value::Null)])), None);
    assert_eq!(
        resolve_values(
            &map(&[
                ("variants", Value::from("bad")),
                ("initial", Value::from("hidden"))
            ]),
            "initial"
        ),
        None
    );
    assert_eq!(
        resolve_values(
            &map(&[
                (
                    "variants",
                    Value::Map(BTreeMap::from([("x".to_string(), Value::Null)]))
                ),
                ("initial", Value::from("x"))
            ]),
            "initial"
        ),
        None
    );
    assert_eq!(
        resolve_values(&map(&[("initial", Value::Int(1))]), "initial"),
        None
    );
    assert_eq!(resolve_values(&BTreeMap::new(), "initial"), None);
}

#[test]
fn style_string_maps_transform_fields_in_a_fixed_order() {
    let values = numbers(&[
        ("opacity", 0.0),
        ("x", 1.0),
        ("y", 2.0),
        ("scale", 3.0),
        ("scaleX", 4.0),
        ("scaleY", 5.0),
        ("rotate", 6.0),
    ]);
    assert_eq!(
        style_string(&values).as_deref(),
        Some(
            "opacity:0;transform:translateX(1px) translateY(2px) scale(3) scaleX(4) scaleY(5) rotate(6deg)"
        )
    );
    assert_eq!(
        style_string(&numbers(&[("x", -0.5), ("rotate", 45.0)])).as_deref(),
        Some("transform:translateX(-0.5px) rotate(45deg)")
    );
    assert_eq!(
        style_string(&BTreeMap::from([
            ("opacity".to_string(), Value::from("0")),
            ("x".to_string(), Value::Float(f64::INFINITY)),
        ])),
        None
    );
    assert_eq!(format_number(-0.0), "0");
    assert_eq!(format_number(2.5), "2.5");
    assert_eq!(format_number(3.0), "3");
}

#[test]
fn renders_motion_element_with_config_initial_style_and_children() {
    let dir = make_temp();
    let page = r#"<link rel="insular-import" href="insular:motion"><motion as="span" initial="{{ { opacity: 0, y: 12 } }}" animate="{{ { opacity: 1, y: 0 } }}" transition="{{ { duration: 0.3, easing: 'ease-out' } }}" while-hover="{{ { scale: 1.1 } }}" while-tap="{{ { scale: 0.9 } }}" class="card" id="hero" style="color: red" data-a="1" aria-label="Hi">Hello {{ name }}</motion>"#;
    let template = analyze_page(&dir, page);
    let props = BTreeMap::from([("name".to_string(), Value::from("Ada"))]);
    let output = render(&template, &props, &AnalyzedSlots::default());

    assert_eq!(
        output,
        r#"<span data-insular-motion="{&quot;animate&quot;:{&quot;opacity&quot;:1,&quot;y&quot;:0},&quot;initial&quot;:{&quot;opacity&quot;:0,&quot;y&quot;:12},&quot;transition&quot;:{&quot;duration&quot;:0.3,&quot;easing&quot;:&quot;ease-out&quot;},&quot;whileHover&quot;:{&quot;scale&quot;:1.1},&quot;whileTap&quot;:{&quot;scale&quot;:0.9}}" data-insular-motion-style="c3952f86f8247468" style="color: red" class="card" id="hero" data-a="1" aria-label="Hi">Hello Ada</span>"#
    );

    let inline = super::super::Context {
        motion_styles: MotionStyleMode::Inline,
        ..Default::default()
    };
    let inline_output =
        super::super::render_with_context(&template, &props, &AnalyzedSlots::default(), &inline);
    assert_eq!(
        inline_output,
        r#"<span data-insular-motion="{&quot;animate&quot;:{&quot;opacity&quot;:1,&quot;y&quot;:0},&quot;initial&quot;:{&quot;opacity&quot;:0,&quot;y&quot;:12},&quot;transition&quot;:{&quot;duration&quot;:0.3,&quot;easing&quot;:&quot;ease-out&quot;},&quot;whileHover&quot;:{&quot;scale&quot;:1.1},&quot;whileTap&quot;:{&quot;scale&quot;:0.9}}" style="opacity:0;transform:translateY(12px); color: red" class="card" id="hero" data-a="1" aria-label="Hi">Hello Ada</span>"#
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn motion_declarations_and_style_id_are_deterministic() {
    assert_eq!(motion_style_id(""), "cbf29ce484222325");
    assert_eq!(motion_style_id("a"), "af63dc4c8601ec8c");
    assert_eq!(motion_style_id("foobar"), "85944171f73967e8");
    assert_eq!(motion_style_id("opacity:0"), "9e40c58ddc60b42c");
    assert_eq!(
        motion_style_id("opacity:0;transform:translateY(12px)"),
        "c3952f86f8247468"
    );

    let config = map(&[
        ("initial", Value::Map(numbers(&[("opacity", 0.0)]))),
        (
            "pathDraw",
            Value::Map(numbers(&[("from", 0.25), ("to", 0.75)])),
        ),
        (
            "pathFollow",
            Value::Map(BTreeMap::from([
                ("path".to_string(), Value::from("M0 0 L100 0")),
                ("from".to_string(), Value::Float(0.5)),
            ])),
        ),
    ]);
    assert_eq!(
        motion_declarations(&config, "path"),
        vec![
            "opacity:0".to_string(),
            "--insular-motion-dash-to:0.25".to_string(),
            "offset-path:path('M0 0 L100 0')".to_string(),
            "offset-distance:50%".to_string(),
            "--insular-motion-path-to:100%".to_string(),
        ]
    );
    assert_eq!(
        motion_style(&config, "path").as_deref(),
        Some(
            "opacity:0;--insular-motion-dash-to:0.25;offset-path:path('M0 0 L100 0');offset-distance:50%;--insular-motion-path-to:100%"
        )
    );
    assert!(motion_declarations(&map(&[("animate", Value::Null)]), "div").is_empty());
    assert_eq!(motion_style(&map(&[("animate", Value::Null)]), "div"), None);
}

#[test]
fn render_element_modes_share_attrs_and_deliver_declarations_differently() {
    let props = map(&[
        ("as", Value::from("path")),
        ("initial", Value::Map(numbers(&[("opacity", 0.0)]))),
        (
            "pathDraw",
            Value::Map(numbers(&[("from", 0.25), ("to", 0.75)])),
        ),
    ]);
    let forwarded = [
        ("class", Some(mrk::attr("class").value("line"))),
        ("style", Some(mrk::attr("style").value("color: red"))),
    ];
    let stylesheet = mrk::Renderable::render(&render_element_with_mode(
        &props,
        Vec::new(),
        &forwarded,
        MotionStyleMode::Stylesheet,
    ));
    assert!(stylesheet.contains(r#"data-insular-motion-style="a2519a46dcb71220""#));
    assert!(stylesheet.contains(r#"style="color: red""#));
    assert!(!stylesheet.contains(r#"style="opacity"#));
    assert!(stylesheet.contains(r#"data-insular-motion-draw="""#));
    assert!(stylesheet.contains(r#"stroke-dashoffset="0.75""#));

    let inline = mrk::Renderable::render(&render_element_with_mode(
        &props,
        Vec::new(),
        &forwarded,
        MotionStyleMode::Inline,
    ));
    assert!(!inline.contains("data-insular-motion-style"));
    assert!(inline.contains(r#"style="opacity:0;--insular-motion-dash-to:0.25; color: red""#));
    assert!(inline.contains(r#"data-insular-motion-draw="""#));
    assert!(inline.contains(r#"stroke-dashoffset="0.75""#));

    let no_declarations = map(&[("animate", Value::Map(numbers(&[("opacity", 1.0)])))]);
    let plain = mrk::Renderable::render(&render_element_with_mode(
        &no_declarations,
        Vec::new(),
        &[],
        MotionStyleMode::Stylesheet,
    ));
    assert!(!plain.contains("data-insular-motion-style"), "{plain}");
    assert!(!plain.contains(" style="), "{plain}");

    let stylesheet_bare = mrk::Renderable::render(&render_element_with_mode(
        &props,
        Vec::new(),
        &[("style", Some(mrk::attr("style")))],
        MotionStyleMode::Stylesheet,
    ));
    assert!(stylesheet_bare.contains(r#"style="""#), "{stylesheet_bare}");
    let stylesheet_omitted = mrk::Renderable::render(&render_element_with_mode(
        &props,
        Vec::new(),
        &[("style", None)],
        MotionStyleMode::Stylesheet,
    ));
    assert!(
        !stylesheet_omitted.contains(r#" style="#),
        "{stylesheet_omitted}"
    );
    assert!(stylesheet_omitted.contains("data-insular-motion-style"));
}

#[test]
fn renders_motion_without_props_as_a_plain_wrapper() {
    let dir = make_temp();
    let template = analyze_page(
        &dir,
        r#"<link rel="insular-import" href="insular:motion"><motion>body</motion>"#,
    );
    let output = render(&template, &BTreeMap::new(), &AnalyzedSlots::default());
    assert_eq!(output, "<div>body</div>");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn renders_motion_with_invalid_as_and_void_main_tag() {
    let dir = make_temp();
    let template = analyze_page(
        &dir,
        r#"<link rel="insular-import" href="insular:motion"><motion as="script" initial="{{ { opacity: 0 } }}">x</motion><motion as="img" animate="{{ { opacity: 1 } }}">ignored</motion>"#,
    );
    let output = render(&template, &BTreeMap::new(), &AnalyzedSlots::default());
    assert_eq!(
        output,
        r#"<div data-insular-motion="{&quot;initial&quot;:{&quot;opacity&quot;:0}}" data-insular-motion-style="9e40c58ddc60b42c">x</div><img data-insular-motion="{&quot;animate&quot;:{&quot;opacity&quot;:1}}">"#
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn render_motion_element_covers_forwarded_omissions_and_class_merges() {
    let props = map(&[("initial", Value::Map(numbers(&[("opacity", 0.0)])))]);
    let rendered = crate::template::motion::render_element(
        &props,
        vec![mrk::Node::from("Hi")],
        &[
            ("class", Some(mrk::attr("class").value("base"))),
            ("class", Some(mrk::attr("class").value("extra"))),
            ("data-active", Some(mrk::attr("data-active"))),
            ("data-x", Some(mrk::attr("data-x").value("1"))),
            ("data-x", None),
        ],
    );
    let html = mrk::Renderable::render(&rendered);
    assert!(html.contains(r#"class="base extra""#), "{html}");
    assert!(html.contains("data-active"), "{html}");
    assert!(!html.contains("data-x"), "{html}");

    let bare_classes = crate::template::motion::render_element(
        &props,
        Vec::new(),
        &[
            ("class", Some(mrk::attr("class"))),
            ("class", Some(mrk::attr("class"))),
            ("class", None),
        ],
    );
    let html = mrk::Renderable::render(&bare_classes);
    assert!(!html.contains("class"), "{html}");
}

#[test]
fn renders_motion_forwarded_style_variants() {
    let dir = make_temp();
    let bare = analyze_page(
        &dir,
        r#"<link rel="insular-import" href="insular:motion"><motion initial="{{ { opacity: 0 } }}" style>Hi</motion>"#,
    );
    let output = render(&bare, &BTreeMap::new(), &AnalyzedSlots::default());
    assert!(output.contains(r#"style="""#), "{output}");

    let omitted = analyze_page(
        &dir,
        r#"<link rel="insular-import" href="insular:motion"><motion initial="{{ { opacity: 0 } }}" style="{{ missing }}">Hi</motion>"#,
    );
    let output = render(&omitted, &BTreeMap::new(), &AnalyzedSlots::default());
    assert!(output.contains("data-insular-motion-style="), "{output}");
    assert!(!output.contains(" style=\""), "{output}");

    let plain = analyze_page(
        &dir,
        r#"<link rel="insular-import" href="insular:motion"><motion style="color: blue">Hi</motion>"#,
    );
    let output = render(&plain, &BTreeMap::new(), &AnalyzedSlots::default());
    assert!(output.contains(r#"style="color: blue""#), "{output}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn renders_motion_with_directives_and_slot_content() {
    let dir = make_temp();
    let template = analyze_page(
        &dir,
        r#"<link rel="insular-import" href="insular:motion"><motion :if="ok" animate="{{ { opacity: 1 } }}">Hi</motion><motion :if="!ok" initial="{{ { opacity: 0 } }}">Bye</motion>"#,
    );
    let props = BTreeMap::from([("ok".to_string(), Value::Bool(true))]);
    let output = render(&template, &props, &AnalyzedSlots::default());
    assert!(output.contains("Hi"), "{output}");
    assert!(!output.contains("Bye"), "{output}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn renders_motion_with_each_items() {
    let dir = make_temp();
    let template = analyze_page(
        &dir,
        r#"<link rel="insular-import" href="insular:motion"><motion :each="item in items" animate="{{ { opacity: 1 } }}">{{ item }}</motion>"#,
    );
    let props = BTreeMap::from([(
        "items".to_string(),
        Value::List(vec![Value::from("a"), Value::from("b")]),
    )]);
    let output = render(&template, &props, &AnalyzedSlots::default());
    assert_eq!(
        output,
        r#"<div data-insular-motion="{&quot;animate&quot;:{&quot;opacity&quot;:1}}">a</div><div data-insular-motion="{&quot;animate&quot;:{&quot;opacity&quot;:1}}">b</div>"#
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn renders_motion_component_wrapper_nodes_not_stamped() {
    let dir = make_temp();
    let template = analyze_page(
        &dir,
        r#"<link rel="insular-import" href="insular:motion"><motion initial="{{ { opacity: 0 } }}">x</motion>"#,
    );
    let Node::Component(_) = template.roots.first().expect("root") else {
        panic!("expected analyzed component root");
    };
    let rendered = render(&template, &BTreeMap::new(), &AnalyzedSlots::default());
    assert!(
        rendered.starts_with("<div data-insular-motion="),
        "{rendered}"
    );
    assert!(!rendered.contains("data-insular-component"), "{rendered}");
}

#[test]
fn motion_forwarded_attribute_whitelist_matches_the_client_builder() {
    for (name, expected) in [
        ("class", true),
        ("id", true),
        ("style", true),
        ("data-x", true),
        ("data-", true),
        ("aria-label", true),
        ("aria-", true),
        ("href", false),
        ("title", false),
        ("key", false),
        ("animate", false),
        ("data", false),
        ("aria", false),
        ("", false),
    ] {
        assert_eq!(
            crate::template::motion::is_forwarded_attr(name),
            expected,
            "{name}"
        );
    }
}

#[test]
fn render_motion_element_ignores_unsupported_forwarded_attributes() {
    let props = map(&[("initial", Value::Map(numbers(&[("opacity", 0.0)])))]);
    let rendered = crate::template::motion::render_element(
        &props,
        vec![mrk::Node::from("Hi")],
        &[
            ("href", Some(mrk::attr("href").value("/x"))),
            ("title", Some(mrk::attr("title").value("t"))),
            ("animate", Some(mrk::attr("animate").value("run"))),
            ("key", Some(mrk::attr("key").value("k"))),
            ("id", Some(mrk::attr("id").value("hero"))),
            ("data-x", Some(mrk::attr("data-x").value("1"))),
            ("aria-label", Some(mrk::attr("aria-label").value("Hi"))),
        ],
    );
    let html = mrk::Renderable::render(&rendered);

    assert!(!html.contains("href"), "{html}");
    assert!(!html.contains("title"), "{html}");
    assert!(!html.contains("animate"), "{html}");
    assert!(!html.contains("key"), "{html}");
    assert!(html.contains(r#"id="hero""#), "{html}");
    assert!(html.contains(r#"data-x="1""#), "{html}");
    assert!(html.contains(r#"aria-label="Hi""#), "{html}");
}

#[test]
fn motion_svg_helpers_classify_tags_attributes_and_path_data() {
    for (tag, expected) in [
        ("svg", true),
        ("g", true),
        ("path", true),
        ("circle", true),
        ("polygon", true),
        ("rect", true),
        ("div", false),
        ("clipPath", false),
        ("", false),
    ] {
        assert_eq!(
            crate::template::motion::is_svg_motion_tag(tag),
            expected,
            "{tag}"
        );
    }

    for (tag, expected) in [
        ("path", true),
        ("circle", true),
        ("ellipse", true),
        ("line", true),
        ("polyline", true),
        ("polygon", true),
        ("rect", true),
        ("svg", false),
        ("g", false),
        ("div", false),
    ] {
        assert_eq!(
            crate::template::motion::is_svg_motion_shape_tag(tag),
            expected,
            "{tag}"
        );
    }

    for (name, expected) in [
        ("d", true),
        ("viewBox", true),
        ("pathLength", true),
        ("stroke-width", true),
        ("role", true),
        ("href", false),
        ("title", false),
    ] {
        assert_eq!(
            crate::template::motion::is_svg_motion_attr(name),
            expected,
            "{name}"
        );
    }

    assert!(crate::template::motion::is_forwarded_motion_attr(
        "d", "path"
    ));
    assert!(!crate::template::motion::is_forwarded_motion_attr(
        "d", "div"
    ));
    assert!(crate::template::motion::is_forwarded_motion_attr(
        "class", "div"
    ));

    for (path, expected) in [
        ("M0 0 L10 10", true),
        ("  m 1,2 c 3 4 5 6 7 8 z ", true),
        ("M0.5 -1e2 A 2 2 0 0 1 4 4", true),
        ("", false),
        ("L0 0", false),
        ("M", false),
        ("M0 0 ' ; drop", false),
        ("M0 0 \\", false),
    ] {
        assert_eq!(
            crate::template::motion::is_valid_svg_path_data(path),
            expected,
            "{path:?}"
        );
    }
}

#[test]
fn renders_svg_motion_path_draw_with_normalized_attributes() {
    let dir = make_temp();
    let template = analyze_page(
        &dir,
        r#"<link rel="insular-import" href="insular:motion"><motion as="path" d="M0 0 L10 0" stroke="black" path-draw="{{ { from: 0.25, to: 0.75 } }}" initial="{{ { opacity: 0 } }}" class="line"></motion>"#,
    );
    let output = render(&template, &BTreeMap::new(), &AnalyzedSlots::default());
    assert_eq!(
        output,
        r#"<path data-insular-motion="{&quot;initial&quot;:{&quot;opacity&quot;:0},&quot;pathDraw&quot;:{&quot;from&quot;:0.25,&quot;to&quot;:0.75}}" data-insular-motion-style="a2519a46dcb71220" d="M0 0 L10 0" stroke="black" class="line" data-insular-motion-draw="" pathLength="1" stroke-dasharray="1" stroke-dashoffset="0.75"></path>"#
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn renders_svg_motion_path_follow_style_and_variants() {
    let dir = make_temp();
    let template = analyze_page(
        &dir,
        r#"<link rel="insular-import" href="insular:motion"><motion as="svg" viewBox="0 0 100 100" role="img" aria-label="Move" path-follow="{{ { path: 'M0 0 L100 0', from: 0.5 } }}"><circle cx="5" cy="5" r="2" fill="red"></circle></motion><motion as="path" path-follow="go" variants="{{ { go: { path: 'M0 0 L10 0', from: 0.25, to: 0.5 } } }}"></motion><motion path-follow="{{ { path: 'M0 0 L1 1' } }}" style="color: red"></motion>"#,
    );
    let output = render(&template, &BTreeMap::new(), &AnalyzedSlots::default());
    let svg_id = motion_style_id(
        "offset-path:path('M0 0 L100 0');offset-distance:50%;--insular-motion-path-to:100%",
    );
    let path_id = motion_style_id(
        "offset-path:path('M0 0 L10 0');offset-distance:25%;--insular-motion-path-to:50%",
    );
    let div_id = motion_style_id(
        "offset-path:path('M0 0 L1 1');offset-distance:0%;--insular-motion-path-to:100%",
    );
    assert_eq!(
        output,
        format!(
            r#"<svg data-insular-motion="{{&quot;pathFollow&quot;:{{&quot;from&quot;:0.5,&quot;path&quot;:&quot;M0 0 L100 0&quot;}}}}" data-insular-motion-style="{svg_id}" viewBox="0 0 100 100" role="img" aria-label="Move" data-insular-motion-follow=""><circle cx="5" cy="5" r="2" fill="red"></circle></svg><path data-insular-motion="{{&quot;pathFollow&quot;:&quot;go&quot;,&quot;variants&quot;:{{&quot;go&quot;:{{&quot;from&quot;:0.25,&quot;path&quot;:&quot;M0 0 L10 0&quot;,&quot;to&quot;:0.5}}}}}}" data-insular-motion-style="{path_id}" data-insular-motion-follow=""></path><div data-insular-motion="{{&quot;pathFollow&quot;:{{&quot;path&quot;:&quot;M0 0 L1 1&quot;}}}}" data-insular-motion-style="{div_id}" style="color: red" data-insular-motion-follow=""></div>"#
        )
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn path_presets_ignore_invalid_values_and_non_shape_draw() {
    let invalid_draw = map(&[
        ("as", Value::from("path")),
        ("pathDraw", Value::Map(numbers(&[("from", 2.0)]))),
    ]);
    let rendered =
        render_element_with_mode(&invalid_draw, Vec::new(), &[], MotionStyleMode::Inline);
    let html = mrk::Renderable::render(&rendered);
    assert!(!html.contains("pathLength"), "{html}");
    assert!(!html.contains("data-insular-motion-draw"), "{html}");

    let wrong_shape = map(&[
        ("as", Value::from("div")),
        ("pathDraw", Value::Map(numbers(&[("from", 0.0)]))),
    ]);
    let rendered = render_element_with_mode(&wrong_shape, Vec::new(), &[], MotionStyleMode::Inline);
    let html = mrk::Renderable::render(&rendered);
    assert!(!html.contains("pathLength"), "{html}");
    assert!(!html.contains("--insular-motion-dash-to"), "{html}");

    let draw_off = map(&[
        ("as", Value::from("path")),
        (
            "pathDraw",
            Value::Map(numbers(&[("from", 1.0), ("to", 0.0)])),
        ),
    ]);
    let rendered = render_element_with_mode(&draw_off, Vec::new(), &[], MotionStyleMode::Inline);
    let html = mrk::Renderable::render(&rendered);
    assert!(html.contains("--insular-motion-dash-to:1"), "{html}");
    assert!(html.contains(r#"stroke-dashoffset="0""#), "{html}");

    let defaults = map(&[
        ("as", Value::from("path")),
        ("pathDraw", Value::Map(BTreeMap::new())),
    ]);
    let rendered = render_element_with_mode(&defaults, Vec::new(), &[], MotionStyleMode::Inline);
    let html = mrk::Renderable::render(&rendered);
    assert!(html.contains("--insular-motion-dash-to:0"), "{html}");
    assert!(html.contains(r#"stroke-dashoffset="1""#), "{html}");

    for follow in [
        map(&[("pathFollow", Value::Map(BTreeMap::new()))]),
        map(&[(
            "pathFollow",
            Value::Map(BTreeMap::from([(
                "path".to_string(),
                Value::from("not a path"),
            )])),
        )]),
        map(&[(
            "pathFollow",
            Value::Map(BTreeMap::from([
                ("path".to_string(), Value::from("M0 0")),
                ("from".to_string(), Value::Int(2)),
            ])),
        )]),
        map(&[(
            "pathFollow",
            Value::Map(BTreeMap::from([("path".to_string(), Value::Int(1))])),
        )]),
    ] {
        let rendered = render_element_with_mode(&follow, Vec::new(), &[], MotionStyleMode::Inline);
        let html = mrk::Renderable::render(&rendered);
        assert!(!html.contains("offset-path"), "{html}");
        assert!(!html.contains("data-insular-motion-follow"), "{html}");
    }

    let invalid_initial = map(&[
        ("initial", Value::Map(numbers(&[("opacity", 0.0)]))),
        (
            "pathDraw",
            Value::Map(numbers(&[("from", 0.5), ("to", 0.5)])),
        ),
    ]);
    assert_eq!(
        crate::template::motion::motion_style(&invalid_initial, "path").as_deref(),
        Some("opacity:0;--insular-motion-dash-to:0.5")
    );
}

#[test]
fn render_svg_motion_forwards_svg_attrs_only_on_svg_targets() {
    let props = map(&[
        ("as", Value::from("path")),
        ("pathDraw", Value::Map(numbers(&[("from", 0.0)]))),
    ]);
    let rendered = crate::template::motion::render_element(
        &props,
        Vec::new(),
        &[
            ("d", Some(mrk::attr("d").value("M0 0"))),
            ("stroke-width", Some(mrk::attr("stroke-width").value("2"))),
            (
                "stroke-dashoffset",
                Some(mrk::attr("stroke-dashoffset").value("0.5")),
            ),
            ("href", Some(mrk::attr("href").value("/x"))),
        ],
    );
    let html = mrk::Renderable::render(&rendered);
    assert!(html.contains(r#"d="M0 0""#), "{html}");
    assert!(html.contains(r#"stroke-width="2""#), "{html}");
    assert!(html.contains(r#"stroke-dashoffset="1""#), "{html}");
    assert!(!html.contains("href"), "{html}");

    let div = map(&[("as", Value::from("div"))]);
    let rendered = crate::template::motion::render_element(
        &div,
        Vec::new(),
        &[("d", Some(mrk::attr("d").value("M0 0")))],
    );
    let html = mrk::Renderable::render(&rendered);
    assert!(!html.contains("M0 0"), "{html}");
}
