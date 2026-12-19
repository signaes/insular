use super::*;
use crate::site::build::SiteError;
use crate::site::config::ConfigError;
use crate::site::index::IndexError;
use crate::site::props::PropError;
use insular_core::{Diagnostic, TemplateError};

#[test]
fn site_error_displays_every_variant() {
    let cases = vec![
        (
            SiteError::Config(ConfigError::InvalidValue {
                field: "out".to_string(),
                message: "bad".to_string(),
            }),
            "invalid value for `out`: bad".to_string(),
        ),
        (
            SiteError::Index(IndexError::MissingDynamicSidecar {
                path: PathBuf::from("pages/[id].html"),
            }),
            "dynamic route `pages/[id].html` is missing its sidecar".to_string(),
        ),
        (
            SiteError::Props(PropError::NotAnObject {
                path: "pages/a.json".to_string(),
            }),
            "`pages/a.json` must be a JSON object".to_string(),
        ),
        (
            SiteError::Template(TemplateError::new(Diagnostic::new(
                "pages/a.html",
                2,
                3,
                "bad tag",
            ))),
            "pages/a.html:2:3: bad tag".to_string(),
        ),
        (
            SiteError::Diagnostics(vec![
                Diagnostic::new("a.html", 1, 2, "one"),
                Diagnostic::new("b.html", 3, 4, "two"),
            ]),
            "a.html:1:2: one\nb.html:3:4: two\n".to_string(),
        ),
        (SiteError::Diagnostics(Vec::new()), String::new()),
        (
            SiteError::Io("disk".to_string()),
            "I/O error: disk".to_string(),
        ),
    ];

    for (error, expected) in cases {
        assert_eq!(error.to_string(), expected);
    }
}

#[test]
fn site_error_from_conversions_wrap_the_inner_error() {
    let config = ConfigError::NotAnObject;
    assert_eq!(SiteError::from(config.clone()), SiteError::Config(config));

    let index = IndexError::OrphanSidecar {
        path: PathBuf::from("pages/a.json"),
    };
    assert_eq!(SiteError::from(index.clone()), SiteError::Index(index));

    let props = PropError::NotAnObject {
        path: "a.json".to_string(),
    };
    assert_eq!(SiteError::from(props.clone()), SiteError::Props(props));

    let template = TemplateError::new(Diagnostic::new("a.html", 1, 1, "boom"));
    assert_eq!(
        SiteError::from(template.clone()),
        SiteError::Template(template)
    );
}
