//! Email template loading and rendering.

use std::path::{Path, PathBuf};

use insular_core::{Slots, Template};

use crate::boilerplate::{resolve_title, wrap};
use crate::components::BuiltinDir;
use crate::error::EmailError;
use crate::functions::EmailFunctions;
use crate::props::EmailProps;
use crate::sanitize::{is_full_document, sanitize_email_nodes, strip_scripts_and_styles};

/// A loaded email template ready to render.
#[derive(Debug)]
pub struct EmailTemplate {
    template: Template,
    // Owns the temporary built-in directory until the template is dropped.
    builtins: BuiltinDir,
    path: PathBuf,
}

impl EmailTemplate {
    /// Load an email template from an `.html` file.
    ///
    /// The file may use any of the built-in `email-*` components without an
    /// explicit import. User components can still be imported with the usual
    /// `<link rel="insular-import" href="...">` tag relative to the template
    /// file.
    pub fn load(path: &Path) -> Result<Self, EmailError> {
        let builtins = BuiltinDir::create()?;
        let mut aliases = insular_core::template::analyze::Aliases::new();

        for (name, alias_path) in builtins.aliases() {
            aliases.insert(name.clone(), alias_path.clone());
        }

        let aliases = aliases.with_components_root(builtins.path().join("components"));
        let source = std::fs::read_to_string(path).map_err(|err| EmailError::Read {
            path: path.to_path_buf(),
            message: err.to_string(),
        })?;
        let source = prepend_builtin_imports(&source);
        let template = Template::parse_with_aliases(&source, path, &aliases).map_err(|err| {
            EmailError::Template {
                message: err.to_string(),
            }
        })?;

        Ok(Self {
            template,
            builtins,
            path: path.to_path_buf(),
        })
    }

    /// Render the template to an email-safe HTML string.
    pub fn render(&self, props: &EmailProps) -> Result<String, EmailError> {
        let ctx = insular_core::template::render::Context {
            functions: &EmailFunctions,
        };
        let core_props = props.inner();
        let mut nodes = self
            .template
            .nodes_with_context(core_props, &Slots::default(), &ctx);

        sanitize_email_nodes(&mut nodes);
        nodes = strip_scripts_and_styles(nodes);

        let body_html = insular::render_nodes(&nodes);

        if is_full_document(&nodes) {
            Ok(body_html)
        } else {
            let title = resolve_title(&nodes, core_props);
            Ok(wrap(&body_html, Some(&title)))
        }
    }

    /// Path to the loaded template file.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Path to the temporary directory holding built-in components.
    pub fn builtins_path(&self) -> &Path {
        self.builtins.path()
    }
}

fn prepend_builtin_imports(source: &str) -> String {
    let mut imports = String::new();

    for (tag, _) in crate::components::BUILTINS {
        imports.push_str(&format!(r#"<link rel="insular-import" href="{tag}">"#));
    }
    format!("{imports}{source}")
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)] // Tests fail fast by panicking; production paths deny both lints.
mod tests {
    use super::*;
    use std::fs;
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_dir() -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("insular-email-template-test-{n}"));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write(path: &Path, content: &str) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        fs::write(path, content).unwrap();
    }

    #[test]
    fn renders_minimal_template_with_boilerplate() {
        let dir = temp_dir();
        let path = dir.join("hello.html");
        write(&path, "<p>Hello, {{ name }}!</p>");

        let template = EmailTemplate::load(&path).unwrap();
        let html = template
            .render(&EmailProps::from_json(r#"{"name":"Ada"}"#).unwrap())
            .unwrap();

        assert!(html.starts_with("<!DOCTYPE"));
        assert!(html.contains("<p>Hello, Ada!</p>"));
        assert!(html.contains("</html>"));
    }

    #[test]
    fn renders_builtin_email_button() {
        let dir = temp_dir();
        let path = dir.join("welcome.html");
        write(
            &path,
            "<email-button href=\"https://example.com\">Click me</email-button>",
        );

        let template = EmailTemplate::load(&path).unwrap();
        let html = template.render(&EmailProps::new()).unwrap();

        assert!(html.contains("<table"));
        assert!(html.contains("href=\"https://example.com\""));
        assert!(html.contains("Click me"));
    }

    #[test]
    fn strips_data_insular_attributes() {
        let dir = temp_dir();
        let path = dir.join("welcome.html");
        write(
            &path,
            r#"<div data-insular-component="card">Hello</div><script>alert(1)</script>"#,
        );

        let template = EmailTemplate::load(&path).unwrap();
        let html = template.render(&EmailProps::new()).unwrap();

        assert!(!html.contains("data-insular-component"));
        assert!(!html.contains("<script>"));
        assert!(html.contains("Hello"));
    }

    #[test]
    fn uses_title_prop() {
        let dir = temp_dir();
        let path = dir.join("welcome.html");
        write(&path, "<p>Hello</p>");

        let template = EmailTemplate::load(&path).unwrap();
        let html = template
            .render(&EmailProps::from_json(r#"{"title":"Welcome"}"#).unwrap())
            .unwrap();

        assert!(html.contains("<title>Welcome</title>"));
    }

    #[test]
    fn full_document_is_not_wrapped() {
        let dir = temp_dir();
        let path = dir.join("welcome.html");
        write(
            &path,
            "<!DOCTYPE html><html><head><title>X</title></head><body><p>Hi</p></body></html>",
        );

        let template = EmailTemplate::load(&path).unwrap();
        let html = template.render(&EmailProps::new()).unwrap();

        assert!(html.starts_with("<!DOCTYPE html>"));
        assert!(!html.contains("PUBLIC \"-//W3C//DTD XHTML 1.0"));
    }

    #[test]
    fn path_returns_loaded_path() {
        let dir = temp_dir();
        let path = dir.join("hello.html");
        write(&path, "<p>Hello</p>");

        let template = EmailTemplate::load(&path).unwrap();
        assert_eq!(template.path(), path.as_path());
    }

    #[test]
    fn builtins_path_holds_builtin_components() {
        let dir = temp_dir();
        let path = dir.join("hello.html");
        write(&path, "<p>Hello</p>");

        let template = EmailTemplate::load(&path).unwrap();
        let builtins = template.builtins_path();

        assert!(builtins.is_dir());
        assert!(builtins.join("components/email-button.html").is_file());
    }

    #[test]
    fn load_missing_file_reports_read_error() {
        let dir = temp_dir();
        let path = dir.join("missing.html");

        let err = EmailTemplate::load(&path).unwrap_err();
        assert!(matches!(
            err,
            EmailError::Read { path: ref p, .. } if p == &path
        ));
    }

    #[test]
    fn load_malformed_template_reports_template_error() {
        let dir = temp_dir();
        let path = dir.join("broken.html");
        write(&path, r#"<div :if="(">broken</div>"#);

        let err = EmailTemplate::load(&path).unwrap_err();
        assert!(matches!(err, EmailError::Template { .. }));
    }
}
