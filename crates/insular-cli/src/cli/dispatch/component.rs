//! Dispatch for `insular component` subcommands.

use std::path::Path;
use std::process::ExitCode;

use crate::cli::args::{
    AddArgs, CloneArgs, ComponentCommand, DowngradeArgs, GenerateArgs, PackageArgs, UpdateArgs,
};
use crate::output::Output;
use crate::{add, clone, dir, generate, package, update};

use super::source::{build_source_string, git_ref_from_args};

/// Execute the selected `component` subcommand.
pub(super) fn run(subcommand: ComponentCommand, output: Output) -> ExitCode {
    match subcommand {
        ComponentCommand::Add(args) => {
            let AddArgs {
                source,
                dir,
                as_name,
                path,
                tag,
                branch,
                rev,
                dry_run,
            } = args;

            match dir::resolve_components_dir(dir.as_deref(), true, Path::new(".")) {
                Ok(components_dir) => add::run(
                    &build_source_string(
                        &source,
                        path.as_deref(),
                        tag.as_deref(),
                        branch.as_deref(),
                        rev.as_deref(),
                    ),
                    &components_dir,
                    as_name.as_deref(),
                    dry_run,
                    output,
                ),
                Err(err) => {
                    output.error(&err.to_string());
                    ExitCode::FAILURE
                }
            }
        }
        ComponentCommand::Package(args) => {
            let PackageArgs { dir, bump, dry_run } = args;
            let component_dir = dir::resolve_site_dir(dir.as_deref(), Path::new("."));
            package::run(&component_dir, bump, dry_run, output)
        }
        ComponentCommand::Generate(args) => {
            let GenerateArgs {
                name,
                dir,
                flat,
                no_js,
                no_css,
                island,
                ts,
                dry_run,
            } = args;

            match dir::resolve_components_dir(dir.as_deref(), true, Path::new(".")) {
                Ok(components_dir) => generate::run(
                    &name,
                    &components_dir,
                    generate::GenerateOptions {
                        flat,
                        no_js,
                        no_css,
                        island,
                        ts,
                        dry_run,
                    },
                    output,
                ),
                Err(err) => {
                    output.error(&err.to_string());
                    ExitCode::FAILURE
                }
            }
        }
        ComponentCommand::Clone(args) => {
            let CloneArgs {
                source,
                dir,
                as_name,
                path,
                tag,
                branch,
                rev,
                dry_run,
            } = args;

            match dir::resolve_components_dir(dir.as_deref(), true, Path::new(".")) {
                Ok(components_dir) => clone::run(
                    &build_source_string(
                        &source,
                        path.as_deref(),
                        tag.as_deref(),
                        branch.as_deref(),
                        rev.as_deref(),
                    ),
                    &components_dir,
                    as_name.as_deref(),
                    dry_run,
                    output,
                ),
                Err(err) => {
                    output.error(&err.to_string());
                    ExitCode::FAILURE
                }
            }
        }
        ComponentCommand::Update(args) => {
            let UpdateArgs {
                path,
                version,
                tag,
                branch,
                rev,
                all,
                force,
                yes,
                dry_run,
                dir,
            } = args;

            match dir::resolve_components_dir(dir.as_deref(), true, Path::new(".")) {
                Ok(components_dir) => {
                    let path_string = path.as_deref().map(|p| p.to_string_lossy().into_owned());
                    update::run_update(
                        path_string.as_deref(),
                        all,
                        &components_dir,
                        version.as_deref(),
                        &update::Options {
                            git_ref: git_ref_from_args(
                                tag.as_deref(),
                                branch.as_deref(),
                                rev.as_deref(),
                            ),
                            force,
                            yes,
                            dry_run,
                        },
                        output,
                    )
                }
                Err(err) => {
                    output.error(&err.to_string());
                    ExitCode::FAILURE
                }
            }
        }
        ComponentCommand::Downgrade(args) => {
            let DowngradeArgs {
                path,
                version,
                tag,
                branch,
                rev,
                force,
                yes,
                dry_run,
                dir,
            } = args;

            match dir::resolve_components_dir(dir.as_deref(), true, Path::new(".")) {
                Ok(components_dir) => {
                    let path_string = path.to_string_lossy().into_owned();
                    update::run_downgrade(
                        &path_string,
                        &components_dir,
                        &version,
                        &update::Options {
                            git_ref: git_ref_from_args(
                                tag.as_deref(),
                                branch.as_deref(),
                                rev.as_deref(),
                            ),
                            force,
                            yes,
                            dry_run,
                        },
                        output,
                    )
                }
                Err(err) => {
                    output.error(&err.to_string());
                    ExitCode::FAILURE
                }
            }
        }
    }
}
