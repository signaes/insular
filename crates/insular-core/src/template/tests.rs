//! Tests for the public `Template` facade.

#![allow(clippy::unwrap_used, clippy::expect_used)] // Tests fail fast by panicking; production paths deny both lints.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::expr::ExprFunctions;
use crate::template::render::Context;
use crate::template::{Aliases, Template};
use crate::{Props, Slots, Value};

static COUNTER: AtomicU64 = AtomicU64::new(0);

fn temp_dir() -> PathBuf {
    let n = COUNTER.fetch_add(1, Ordering::SeqCst);
    let dir =
        std::env::temp_dir().join(format!("insular-template-test-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

struct FixedFunctions;

impl ExprFunctions for FixedFunctions {
    fn call(&self, name: &str, _args: &[Value]) -> Option<Value> {
        if name == "fixed" {
            Some(Value::from("value"))
        } else {
            None
        }
    }
}

#[test]
fn parses_and_renders_template_string() {
    let origin = Path::new("page.html");
    let template = Template::parse("<p>{{ name }}</p>", origin).unwrap();
    assert_eq!(template.origin(), origin);
    assert_eq!(template.props(), ["name".to_string()]);
    assert_eq!(template.analyzed().roots.len(), 1);

    let props: Props = BTreeMap::from([("name".to_string(), Value::from("Ada"))]);
    let slots = Slots::default();
    assert_eq!(template.render(&props, &slots), "<p>Ada</p>");
    assert_eq!(
        template.render_with_context(&props, &slots, &Context::default()),
        "<p>Ada</p>"
    );
    let nodes = template.nodes(&props, &slots);
    assert_eq!(nodes.len(), 1);
    let nodes = template.nodes_with_context(&props, &slots, &Context::default());
    assert_eq!(nodes.len(), 1);
}

#[test]
fn parses_with_aliases_and_uses_function_context() {
    let origin = Path::new("page.html");
    let aliases = Aliases::new();
    let template = Template::parse_with_aliases("<p>{{ fixed() }}</p>", origin, &aliases).unwrap();
    let functions = FixedFunctions;
    let ctx = Context {
        functions: &functions,
        motion_styles: crate::template::motion::MotionStyleMode::default(),
    };
    assert_eq!(
        template.render_with_context(&Props::new(), &Slots::default(), &ctx),
        "<p>value</p>"
    );
    assert_eq!(
        template
            .nodes_with_context(&Props::new(), &Slots::default(), &ctx)
            .len(),
        1
    );
}

#[test]
fn parses_template_files() {
    let dir = temp_dir();
    let path = dir.join("card.html");
    std::fs::write(&path, "<article>Hi</article>").unwrap();

    let template = Template::parse_file(&path).unwrap();
    assert_eq!(
        template.render(&Props::new(), &Slots::default()),
        "<article>Hi</article>"
    );

    let with_aliases = Template::parse_file_with_aliases(&path, &Aliases::new()).unwrap();
    assert_eq!(with_aliases.origin(), path.as_path());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn reports_missing_template_files() {
    let path = Path::new("does-not-exist/page.html");
    let err = Template::parse_file(path).unwrap_err();
    assert!(err.to_string().contains("cannot read file"));
    let err = Template::parse_file_with_aliases(path, &Aliases::new()).unwrap_err();
    assert!(err.to_string().contains("cannot read file"));
}

#[test]
fn parses_page_sources_and_files() {
    let source = "<template slot=\"aside\"><p>Aside</p></template><h1>Home</h1>";
    let origin = Path::new("page.html");
    let page = Template::parse_page(source, origin).unwrap();
    assert_eq!(page.template.origin(), origin);
    assert!(page.named_slots.contains_key("aside"));

    let page = Template::parse_page_with_aliases(source, origin, &Aliases::new()).unwrap();
    assert!(page.named_slots.contains_key("aside"));

    let dir = temp_dir();
    let path = dir.join("page.html");
    std::fs::write(&path, source).unwrap();
    let page = Template::parse_page_file(&path).unwrap();
    assert!(page.named_slots.contains_key("aside"));
    let page = Template::parse_page_file_with_aliases(&path, &Aliases::new()).unwrap();
    assert!(page.named_slots.contains_key("aside"));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn reports_missing_page_files() {
    let path = Path::new("does-not-exist/page.html");
    let err = Template::parse_page_file(path).unwrap_err();
    assert!(err.to_string().contains("cannot read file"));
    let err = Template::parse_page_file_with_aliases(path, &Aliases::new()).unwrap_err();
    assert!(err.to_string().contains("cannot read file"));
}

#[test]
fn converts_slots_into_analyzed_raw_nodes() {
    use crate::template::ast::AnalyzedSlots;

    let slots = Slots {
        default: vec![mrk::Node::Text("default".into())],
        named: BTreeMap::from([("footer".to_string(), vec![mrk::Node::Text("named".into())])]),
    };
    let analyzed = AnalyzedSlots::from(&slots);
    assert_eq!(analyzed.default.len(), 1);
    assert_eq!(analyzed.named["footer"].len(), 1);
    assert!(matches!(
        analyzed.default[0],
        crate::template::ast::Node::Raw(_)
    ));
    assert!(matches!(
        analyzed.named["footer"][0],
        crate::template::ast::Node::Raw(_)
    ));

    let template = Template::parse(
        "<main><slot></slot><slot name=\"footer\"></slot></main>",
        Path::new("layout.html"),
    )
    .unwrap();
    let output = template.render(&Props::new(), &slots);
    assert_eq!(output, "<main>defaultnamed</main>");
}

#[test]
fn template_error_display_propagates_writer_errors() {
    struct FailingWriter;

    impl std::fmt::Write for FailingWriter {
        fn write_str(&mut self, _s: &str) -> std::fmt::Result {
            Err(std::fmt::Error)
        }
    }

    let error = crate::TemplateError::new(crate::Diagnostic::new("page.html", 1, 1, "boom"));
    let mut writer = FailingWriter;
    assert!(std::fmt::write(&mut writer, format_args!("{error}")).is_err());
}

#[test]
fn converts_between_template_and_analyzed_ast() {
    let analyzed =
        crate::template::analyze::analyze("<p>{{ x }}</p>", Path::new("page.html")).unwrap();
    let template = Template::from(analyzed.clone());
    assert_eq!(template.props(), ["x".to_string()]);

    let round_trip: crate::template::ast::Template = template.into();
    assert_eq!(round_trip.origin, analyzed.origin);
    assert_eq!(round_trip.props, analyzed.props);
}
