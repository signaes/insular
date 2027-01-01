//! `insular email` subcommand — render an email template to HTML.

use std::path::Path;
use std::process::ExitCode;

use insular_email::{EmailProps, EmailTemplate};

use crate::output::Output;

/// Run `insular email render <file>`.
pub fn run_render(
    file: &Path,
    props: Option<&str>,
    out: Option<&Path>,
    output: Output,
) -> ExitCode {
    let template = match EmailTemplate::load(file) {
        Ok(template) => template,
        Err(err) => {
            output.error(&err.to_string());
            return ExitCode::FAILURE;
        }
    };

    let props = match props {
        Some(source) => match EmailProps::from_json(source) {
            Ok(props) => props,
            Err(err) => {
                output.error(&err.to_string());
                return ExitCode::FAILURE;
            }
        },
        None => EmailProps::new(),
    };

    let html = match template.render(&props) {
        Ok(html) => html,
        Err(err) => {
            output.error(&err.to_string());
            return ExitCode::FAILURE;
        }
    };

    match out {
        Some(path) => match std::fs::write(path, &html) {
            Ok(()) => {
                output.print_text(&format!("rendered `{}`", path.display()));
                ExitCode::SUCCESS
            }
            Err(err) => {
                output.error(&format!("cannot write `{}`: {err}", path.display()));
                ExitCode::FAILURE
            }
        },
        None => {
            output.print_text(&html);
            ExitCode::SUCCESS
        }
    }
}

/// Run `insular email types [--out <file>]`.
pub fn run_types(out: Option<&Path>, output: Output) -> ExitCode {
    let types = insular_email::authoring_types();

    match out {
        Some(path) => match std::fs::write(path, types) {
            Ok(()) => {
                output.print_text(&format!("wrote `{}`", path.display()));
                ExitCode::SUCCESS
            }
            Err(err) => {
                output.error(&format!("cannot write `{}`: {err}", path.display()));
                ExitCode::FAILURE
            }
        },
        None => {
            output.print_text(types);
            ExitCode::SUCCESS
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)] // Tests fail fast by panicking; production paths deny both lints.
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_dir(name: &str) -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "insular-cli-email-{}-{name}-{n}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn tsx_fixture(dir: &Path) -> PathBuf {
        let path = dir.join("welcome.tsx");
        std::fs::write(
            &path,
            r#"
import { defineEmail } from "@insular/email";
export const Welcome = defineEmail({
  name: "welcome",
  render: ({ props }: any) => (
    <email-container>
      <email-text>Hi {props.name}</email-text>
    </email-container>
  ),
});
export default Welcome;
"#,
        )
        .unwrap();
        path
    }

    #[test]
    fn renders_tsx_template_to_file() {
        let dir = temp_dir("render");
        let template = tsx_fixture(&dir);
        let out = dir.join("welcome.html");
        let code = run_render(
            &template,
            Some(r#"{"name":"Ada"}"#),
            Some(&out),
            Output::Text,
        );
        assert_eq!(code, ExitCode::SUCCESS);
        let html = std::fs::read_to_string(&out).unwrap();
        assert!(html.contains("Hi Ada"));
        assert!(html.contains("<!DOCTYPE html"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn reports_render_errors() {
        let dir = temp_dir("errors");
        let missing = dir.join("missing.tsx");
        assert_eq!(
            run_render(&missing, None, None, Output::Text),
            ExitCode::FAILURE
        );

        let template = tsx_fixture(&dir);
        assert_eq!(
            run_render(&template, Some("not json"), None, Output::Text),
            ExitCode::FAILURE
        );
        let dir_out = dir.join("out");
        std::fs::create_dir_all(&dir_out).unwrap();
        assert_eq!(
            run_render(&template, None, Some(&dir_out), Output::Text),
            ExitCode::FAILURE
        );

        let invalid = dir.join("invalid.tsx");
        std::fs::write(
            &invalid,
            "export const Bad = defineEmail({ name: \"bad\", render: () => <button>x</button> });\n",
        )
        .unwrap();
        assert_eq!(
            run_render(&invalid, None, None, Output::Text),
            ExitCode::FAILURE
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn writes_authoring_types_and_reports_write_errors() {
        let dir = temp_dir("types");
        let out = dir.join("email.d.ts");
        assert_eq!(run_types(Some(&out), Output::Text), ExitCode::SUCCESS);
        let types = std::fs::read_to_string(&out).unwrap();
        assert!(types.contains("export function defineEmail"));
        assert_eq!(run_types(None, Output::Text), ExitCode::SUCCESS);

        let blocked = dir.join("blocked");
        std::fs::create_dir_all(&blocked).unwrap();
        assert_eq!(run_types(Some(&blocked), Output::Text), ExitCode::FAILURE);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
