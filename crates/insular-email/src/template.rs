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
    /// Load an email template from an `.html` or `.tsx` file.
    ///
    /// The file may use any of the built-in `email-*` components without an
    /// explicit import. User components can still be imported with the usual
    /// `<link rel="insular-import" href="...">` tag relative to the template
    /// file, or from TSX with default imports of local email components.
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
        let template = if is_tsx_path(path) {
            load_tsx_template(&source, path, aliases)?
        } else {
            let source = prepend_builtin_imports(&source);
            Template::parse_with_aliases(&source, path, &aliases).map_err(template_error)?
        };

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
            // Email clients strip external stylesheets, so email rendering
            // keeps any motion declarations inline.
            motion_styles: insular_core::template::motion::MotionStyleMode::Inline,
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

fn is_tsx_path(path: &Path) -> bool {
    path.extension().and_then(|ext| ext.to_str()) == Some("tsx")
}

fn template_error(error: insular_core::TemplateError) -> EmailError {
    EmailError::Template {
        message: error.to_string(),
    }
}

fn load_tsx_template(
    source: &str,
    path: &Path,
    aliases: insular_core::template::analyze::Aliases,
) -> Result<Template, EmailError> {
    let builtin_tags: Vec<&str> = crate::components::BUILTINS
        .iter()
        .map(|(tag, _)| *tag)
        .collect();
    let compiled = insular::site::tsx::compile_email_tsx(source, path, &builtin_tags).map_err(
        |diagnostics| EmailError::Diagnostics {
            messages: diagnostics
                .iter()
                .map(format_diagnostic)
                .collect::<Vec<_>>(),
        },
    )?;

    let mut aliases = aliases;
    for (component_path, template) in compiled.components {
        aliases = aliases.with_precompiled(component_path, template);
    }

    Template::parse_with_aliases(&compiled.template, path, &aliases).map_err(template_error)
}

fn format_diagnostic(diagnostic: &insular_core::Diagnostic) -> String {
    format!(
        "{}:{}:{}: {}",
        diagnostic.path.display(),
        diagnostic.line,
        diagnostic.column,
        diagnostic.message
    )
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
    fn builtin_defaults_render_from_tokens() {
        let dir = temp_dir();
        let path = dir.join("defaults.html");
        write(
            &path,
            r#"<email-container>
  <email-section>
    <email-row>
      <email-column>
        <email-text>Hello</email-text>
        <email-button href="https://example.com">Go</email-button>
        <email-link href="https://example.com">Link</email-link>
        <email-divider></email-divider>
      </email-column>
    </email-row>
  </email-section>
</email-container>"#,
        );

        let template = EmailTemplate::load(&path).unwrap();
        let html = template.render(&EmailProps::new()).unwrap();
        let tokens = crate::tokens::TOKENS;

        for (name, value) in tokens {
            assert!(
                html.contains(*value),
                "rendered output missing {name}={value}"
            );
        }

        assert!(html.contains("background-color: #ffffff"));
        assert!(html.contains("color: #333333"));
        assert!(html.contains("padding: 12px 24px"));
        assert!(html.contains("border-top: 1px solid #8c8c8c"));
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
    fn escapes_title_prop_text() {
        let dir = temp_dir();
        let path = dir.join("welcome.html");
        write(&path, "<p>Hello</p>");

        let template = EmailTemplate::load(&path).unwrap();
        let props = EmailProps::from_json(r#"{"title":"</title><script>x</script>"}"#).unwrap();
        let html = template.render(&props).unwrap();

        assert!(html.contains("<title>&lt;/title&gt;&lt;script&gt;x&lt;/script&gt;</title>"));
        assert!(!html.contains("</title><script>"));
        assert!(!html.contains("<script>"));
        assert!(html.contains("<p>Hello</p>"));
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

    #[test]
    fn renders_tsx_template_with_builtins_props_conditionals_lists_and_escaping() {
        let dir = temp_dir();
        let path = dir.join("welcome.tsx");
        write(
            &path,
            r#"
import { defineEmail, EmailButton, EmailText } from "@insular/email";
export type Props = {
  name: string;
  show: boolean;
  items: { label: string; url: string }[];
};
export const Welcome = defineEmail<Props>({
  name: "welcome",
  render: ({ props }: { props: Props }) => (
    <email-container>
      <email-section>
        <EmailText>Hi {props.name}</EmailText>
        {props.show ? <email-button href="https://example.com">Go</email-button> : null}
        {props.items.map((item) => (
          <EmailButton href={item.url}>{item.label}</EmailButton>
        ))}
      </email-section>
    </email-container>
  ),
});
export default Welcome;
"#,
        );

        let template = EmailTemplate::load(&path).unwrap();
        let props = EmailProps::from_json(
            r#"{
  "name": "<b>Ada</b>",
  "show": true,
  "items": [
    {"label": "One", "url": "https://example.com/1"},
    {"label": "Two", "url": "https://example.com/2"}
  ]
}"#,
        )
        .unwrap();
        let html = template.render(&props).unwrap();
        let again = template.render(&props).unwrap();

        assert_eq!(html, again);
        assert!(html.starts_with("<!DOCTYPE html"));
        assert!(html.contains("<table"));
        assert!(html.contains("Hi &lt;b&gt;Ada&lt;/b&gt;"));
        assert!(html.contains("href=\"https://example.com/1\""));
        assert!(html.contains("href=\"https://example.com/2\""));
        assert!(html.contains("One"));
        assert!(html.contains("Go"));
        assert!(!html.contains("data-insular-"));
        assert!(!html.contains("<script"));
        assert!(!html.contains("salt"));
    }

    #[test]
    fn tsx_template_matches_snapshot_with_boilerplate() {
        let dir = temp_dir();
        let path = dir.join("hello.tsx");
        write(
            &path,
            r#"
import { defineEmail } from "@insular/email";
export const Hello = defineEmail({
  name: "hello",
  render: () => <p>Hello, Ada!</p>,
});
export default Hello;
"#,
        );
        let template = EmailTemplate::load(&path).unwrap();
        let html = template.render(&EmailProps::new()).unwrap();
        let expected = r#"<!DOCTYPE html PUBLIC "-//W3C//DTD XHTML 1.0 Transitional//EN" "http://www.w3.org/TR/xhtml1/DTD/xhtml1-transitional.dtd">
<html xmlns="http://www.w3.org/1999/xhtml" lang="en">
<head>
  <meta http-equiv="Content-Type" content="text/html; charset=UTF-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1.0" />
  <title></title>
  <!--[if mso]>
  <noscript>
    <xml>
      <o:OfficeDocumentSettings>
        <o:PixelsPerInch>96</o:PixelsPerInch>
      </o:OfficeDocumentSettings>
    </xml>
  </noscript>
  <![endif]-->
</head>
<body style="margin:0;padding:0;background-color:#ffffff;">
  <p>Hello, Ada!</p>
</body>
</html>"#;
        assert_eq!(html, expected);
        assert!(
            EmailTemplate::load(&path)
                .unwrap()
                .render(&EmailProps::new())
                .unwrap()
                .contains("<p>Hello, Ada!</p>")
        );
    }

    #[test]
    fn renders_tsx_local_components_with_default_and_named_slots() {
        let dir = temp_dir();
        write(
            &dir.join("footer.tsx"),
            r#"
import { defineEmail } from "@insular/email";
export type Props = { label?: string };
export const Footer = defineEmail<Props>({
  name: "email-footer",
  render: ({ props }: { props: Props }) => (
    <email-section>
      <slot />
      <slot name="note">Fallback note</slot>
      <email-text>{props.label ?? "Default label"}</email-text>
    </email-section>
  ),
});
export default Footer;
"#,
        );
        write(
            &dir.join("badge.html"),
            "<span class=\"badge\">{{ text }}</span>",
        );
        let path = dir.join("welcome.tsx");
        write(
            &path,
            r#"
import { defineEmail } from "@insular/email";
import Footer from "./footer.tsx";
import Badge from "./badge.html";
export const Welcome = defineEmail({
  name: "welcome",
  render: ({ props }: any) => (
    <email-container>
      <Footer label={props.label}>
        <email-text>Body</email-text>
        <template slot="note"><email-text>{props.note}</email-text></template>
      </Footer>
      <Footer>
        <email-text>Second body</email-text>
      </Footer>
      <Badge text={props.label} />
    </email-container>
  ),
});
export default Welcome;
"#,
        );
        let template = EmailTemplate::load(&path).unwrap();
        let props = EmailProps::from_json(r#"{"label":"<Ada>","note":"Named"}"#).unwrap();
        let html = template.render(&props).unwrap();

        assert!(html.contains("Body"));
        assert!(html.contains("Named"));
        assert!(html.contains("Default label"));
        assert!(html.contains("Second body"));
        assert!(html.contains("Fallback note"));
        assert!(html.contains("&lt;Ada&gt;"));
        assert!(html.contains("<span class=\"badge\""));
        assert!(!html.contains("data-insular-"));
    }

    #[test]
    fn tsx_load_reports_all_located_diagnostics() {
        let dir = temp_dir();
        let path = dir.join("unsafe.tsx");
        write(
            &path,
            r#"
import { defineEmail } from "@insular/email";
import { state } from "@insular/runtime";
export const Bad = defineEmail({
  name: "bad",
  state: 1,
  render: () => (
    <email-container>
      <button>Click</button>
      <script>alert(1)</script>
      <email-text salt={{ click: "go" }}>Hi</email-text>
    </email-container>
  ),
});
export default Bad;
"#,
        );

        let err = EmailTemplate::load(&path).unwrap_err();
        let all = err.to_string();
        assert!(all.contains(&format!("{}:3:1:", path.display())), "{all}");
        assert!(all.contains("`@insular/runtime` is not supported"), "{all}");
        assert!(all.contains("does not support `state`"), "{all}");
        assert!(all.contains("`<button>` is not allowed"), "{all}");
        assert!(all.contains("`<script>` is not allowed"), "{all}");
        assert!(all.contains("salt bindings are not supported"), "{all}");
        assert!(
            matches!(err, EmailError::Diagnostics { ref messages } if messages.len() >= 5),
            "{all}"
        );
    }

    #[test]
    fn tsx_load_maps_analyzer_diagnostics_to_template_error() {
        let dir = temp_dir();
        write(
            &dir.join("card.tsx"),
            r#"
import { defineEmail } from "@insular/email";
export const Card = defineEmail({
  name: "email-card",
  render: () => <email-section><slot name="footer">fallback</slot></email-section>,
});
export default Card;
"#,
        );
        let path = dir.join("mail.tsx");
        write(
            &path,
            r#"
import { defineEmail } from "@insular/email";
import Card from "./card.tsx";
export const Mail = defineEmail({
  name: "mail",
  render: () => <email-container><Card>unmatched</Card></email-container>,
});
export default Mail;
"#,
        );
        let err = EmailTemplate::load(&path).unwrap_err();
        assert!(
            matches!(err, EmailError::Template { ref message } if message.contains("slot")),
            "{err}"
        );
    }

    #[test]
    fn tsx_load_missing_file_reports_read_error() {
        let dir = temp_dir();
        let path = dir.join("missing.tsx");
        let err = EmailTemplate::load(&path).unwrap_err();
        assert!(matches!(
            err,
            EmailError::Read { path: ref p, .. } if p == &path
        ));
    }
}
