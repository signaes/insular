use super::*;
use crate::runtime::config::ConfigError;
use crate::runtime::index::IndexError;
use crate::runtime::js_view_codegen::JsCodegenError;
use crate::view_engine::ViewEngineError;
use insular_core::{Diagnostic, TemplateError};

#[test]
fn view_engine_error_displays_every_variant() {
    let cases = vec![
        (
            ViewEngineError::Config(ConfigError::NotAnObject),
            "config must be a JSON object",
        ),
        (
            ViewEngineError::Index(IndexError::OrphanSidecar {
                path: PathBuf::from("pages/a.json"),
            }),
            "sidecar `pages/a.json` has no matching page",
        ),
        (
            ViewEngineError::Template(TemplateError::new(Diagnostic::new("a.html", 1, 2, "bad"))),
            "a.html:1:2: bad",
        ),
        (
            ViewEngineError::NotFound {
                kind: "component",
                name: "card".to_string(),
            },
            "component `card` not found",
        ),
        (
            ViewEngineError::JsCodegen(JsCodegenError::EmptyTemplate),
            "cannot generate a view for an empty template",
        ),
        (
            ViewEngineError::Diagnostics(vec![
                Diagnostic::new("a.html", 1, 2, "one"),
                Diagnostic::new("b.html", 3, 4, "two"),
            ]),
            "a.html:1:2: one\nb.html:3:4: two\n",
        ),
        (ViewEngineError::Diagnostics(Vec::new()), ""),
    ];

    for (error, expected) in cases {
        assert_eq!(error.to_string(), expected.to_string());
    }
}

#[test]
fn view_engine_error_from_conversions_wrap_the_inner_error() {
    let config = ConfigError::NotAnObject;
    assert_eq!(
        ViewEngineError::from(config.clone()),
        ViewEngineError::Config(config)
    );

    let index = IndexError::OrphanSidecar {
        path: PathBuf::from("pages/a.json"),
    };
    assert_eq!(
        ViewEngineError::from(index.clone()),
        ViewEngineError::Index(index)
    );

    let template = TemplateError::new(Diagnostic::new("a.html", 1, 1, "boom"));
    assert_eq!(
        ViewEngineError::from(template.clone()),
        ViewEngineError::Template(template)
    );

    let codegen = JsCodegenError::MultipleRoots;
    assert_eq!(
        ViewEngineError::from(codegen.clone()),
        ViewEngineError::JsCodegen(codegen)
    );
}
