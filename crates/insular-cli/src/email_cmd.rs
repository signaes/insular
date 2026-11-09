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
