//! Dispatch parsed CLI commands to their implementations.

use std::path::Path;
use std::process::ExitCode;

use crate::output::Output;
use crate::{build_cmd, check, completions, convert_cmd, css_check, dir, docs_cmd, new};
use crate::{health, status, test_cmd, version_cmd};

#[cfg(feature = "email")]
use crate::email_cmd;
#[cfg(feature = "server")]
use crate::{dev, gallery};

use super::Command;
use super::args::ConvertCommand;
#[cfg(feature = "email")]
use super::args::EmailCommand;

mod component;
mod source;

/// Execute the selected command and return the process exit code.
pub(super) fn run(command: Command, output: Output) -> ExitCode {
    match command {
        Command::New { dir } => new::run(&dir, output),
        Command::Component { subcommand } => component::run(subcommand, output),
        Command::Check { dir, css } => {
            let dir = dir::resolve_site_dir(dir.as_deref(), Path::new("."));

            if css {
                css_check::run(&dir, output)
            } else {
                check::run(&dir, output)
            }
        }
        Command::Test {
            components_dir,
            update,
            verify,
        } => match dir::resolve_components_dir(components_dir.as_deref(), false, Path::new(".")) {
            Ok(dir) => test_cmd::run(&dir, update, verify, output),
            Err(err) => {
                output.error(&err.to_string());
                ExitCode::FAILURE
            }
        },
        Command::Build {
            dir,
            out,
            no_clean,
            dry_run,
        } => {
            let dir = dir::resolve_site_dir(dir.as_deref(), Path::new("."));
            build_cmd::run(&dir, out, !no_clean, dry_run, output)
        }
        Command::Status { dir } => {
            let dir = dir::resolve_site_dir(dir.as_deref(), Path::new("."));
            status::run(&dir, output)
        }
        Command::Health { dir } => {
            let dir = dir::resolve_site_dir(dir.as_deref(), Path::new("."));
            health::run(&dir, output)
        }
        #[cfg(feature = "server")]
        Command::Dev {
            dir,
            port,
            open,
            no_serve,
        } => {
            let dir = dir::resolve_site_dir(dir.as_deref(), Path::new("."));
            dev::run(&dir, port, open, no_serve, output)
        }
        #[cfg(feature = "server")]
        Command::Gallery {
            components_dir,
            port,
            open,
        } => match dir::resolve_components_dir(components_dir.as_deref(), false, Path::new(".")) {
            Ok(dir) => gallery::run(&dir, port, open, output),
            Err(err) => {
                output.error(&err.to_string());
                ExitCode::FAILURE
            }
        },
        Command::Version => version_cmd::run(output),
        Command::Completions { shell } => completions::run(shell, output),
        Command::Docs {
            topic,
            list,
            search,
        } => docs_cmd::run(topic.as_deref(), list, search.as_deref(), output),
        Command::Man { topic } => docs_cmd::run_man(topic.as_deref(), output),
        Command::Convert { subcommand } => match subcommand {
            ConvertCommand::Colors { to, write, paths } => {
                convert_cmd::run(&paths, to, write, output)
            }
        },
        #[cfg(feature = "lsp")]
        Command::Lsp => match insular_lsp::run_blocking() {
            Ok(()) => ExitCode::SUCCESS,
            Err(err) => {
                output.error(&err.to_string());
                ExitCode::FAILURE
            }
        },
        #[cfg(feature = "email")]
        Command::Email { subcommand } => match subcommand {
            EmailCommand::Render { file, props, out } => {
                email_cmd::run_render(file.as_path(), props.as_deref(), out.as_deref(), output)
            }
            EmailCommand::Types { out } => email_cmd::run_types(out.as_deref(), output),
        },
    }
}
