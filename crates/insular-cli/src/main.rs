//! CLI entry point for the `insular` static-site generator.
//!
//! This crate is the only `insular` crate that takes third-party dependencies.
//! The heavier server dependencies (`axum`, `tokio`, `notify`, …) are optional
//! and only enabled by the `server` feature, which powers the `dev` and
//! `gallery` subcommands.

#![deny(missing_docs)]

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use clap_complete::Shell;

mod add;
mod build_cmd;
mod check;
mod clone;
mod completions;
mod convert_cmd;
#[cfg(feature = "server")]
mod dev;
mod diagnostic;
mod dir;
mod docs_cmd;
#[cfg(feature = "email")]
mod email_cmd;
#[cfg(feature = "server")]
mod gallery;
mod generate;
mod git;
mod health;
mod lock;
mod new;
mod output;
mod package;
mod status;
mod test_cmd;
mod update;
mod version_cmd;

/// The `insular` static-site generator.
#[derive(Parser)]
#[command(name = "insular", version, about = "HTML components and static sites")]
struct Cli {
    /// Emit machine-readable JSON output instead of human-readable text.
    #[arg(long, global = true)]
    json: bool,

    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Create a new site scaffold.
    New {
        /// Directory to create.
        dir: PathBuf,
    },

    /// Component lifecycle commands: add, package, generate, clone.
    Component {
        #[command(subcommand)]
        subcommand: ComponentCommand,
    },

    /// Check a site or component tree for problems.
    Check {
        /// Directory to check. Defaults to the current directory.
        dir: Option<PathBuf>,
    },

    /// Run snapshot tests for components.
    Test {
        /// Directory containing components. Defaults to ./components.
        components_dir: Option<PathBuf>,

        /// Update snapshots to match current output.
        #[arg(short, long)]
        update: bool,

        /// Fail if any snapshot is missing.
        #[arg(long)]
        verify: bool,
    },

    /// Build a static site.
    Build {
        /// Directory to build. Defaults to the current directory.
        dir: Option<PathBuf>,

        /// Output directory override, relative to the site root.
        #[arg(long)]
        out: Option<PathBuf>,

        /// Do not clean the output directory before writing.
        #[arg(long)]
        no_clean: bool,

        /// Describe the build without writing any files.
        #[arg(long)]
        dry_run: bool,
    },

    /// Report project status: components, aliases, themes, lock, snapshots.
    Status {
        /// Directory to report on. Defaults to the current directory.
        dir: Option<PathBuf>,
    },

    /// Run health checks: config, components, snapshots, lock, build readiness.
    Health {
        /// Directory to check. Defaults to the current directory.
        dir: Option<PathBuf>,
    },

    /// Build, serve, and watch for changes.
    #[cfg(feature = "server")]
    Dev {
        /// Directory to serve. Defaults to the current directory.
        dir: Option<PathBuf>,

        /// Port to listen on.
        #[arg(long, default_value_t = 4000)]
        port: u16,

        /// Open the site in a browser.
        #[arg(long)]
        open: bool,
    },

    /// Serve a component gallery.
    #[cfg(feature = "server")]
    Gallery {
        /// Directory containing components. Defaults to ./components.
        components_dir: Option<PathBuf>,

        /// Port to listen on.
        #[arg(long, default_value_t = 4002)]
        port: u16,

        /// Open the gallery in a browser.
        #[arg(long)]
        open: bool,
    },

    /// Generate a shell completion script.
    Completions {
        /// Shell to generate completions for.
        shell: Shell,
    },

    /// View embedded documentation.
    Docs {
        /// Topic to display. Defaults to the documentation index.
        topic: Option<String>,

        /// List available topics.
        #[arg(short, long)]
        list: bool,

        /// Search for a term across all topics (case-insensitive).
        #[arg(short, long, value_name = "TERM")]
        search: Option<String>,
    },

    /// Print the full embedded manual, or a single chapter.
    Man {
        /// Topic to display. When omitted, the full manual is printed.
        topic: Option<String>,
    },

    /// Convert values in project files.
    Convert {
        #[command(subcommand)]
        subcommand: ConvertCommand,
    },

    /// Show the insular version.
    Version,

    /// Start the Language Server Protocol server.
    #[cfg(feature = "lsp")]
    Lsp,

    /// Email composition commands.
    #[cfg(feature = "email")]
    Email {
        #[command(subcommand)]
        subcommand: EmailCommand,
    },
}

#[derive(Subcommand)]
enum EmailCommand {
    /// Render an email template to HTML.
    Render {
        /// Path to the `.html` email template.
        file: PathBuf,

        /// JSON props object to pass to the template.
        #[arg(short, long)]
        props: Option<String>,

        /// Output file. Prints to stdout when omitted.
        #[arg(short, long)]
        out: Option<PathBuf>,
    },
}

#[derive(Subcommand)]
enum ConvertCommand {
    /// Convert color values to another color space.
    Colors {
        /// Target color space.
        #[arg(long, value_enum, default_value = "oklch")]
        to: convert_cmd::ColorSpace,

        /// Write changes in place instead of previewing them.
        #[arg(short, long)]
        write: bool,

        /// Files or directories to process.
        paths: Vec<PathBuf>,
    },
}

#[derive(Subcommand)]
enum ComponentCommand {
    /// Add a versioned component from a URL, local path, or git repository.
    Add {
        /// URL, local path, or git URL to the component.
        source: String,

        /// Directory to install the component into. Defaults to ./components.
        #[arg(short, long)]
        dir: Option<PathBuf>,

        /// Local name for the installed component.
        #[arg(short, long)]
        as_name: Option<String>,

        /// Path inside the git repository that contains the component.
        #[arg(long)]
        path: Option<String>,

        /// Git tag to install.
        #[arg(long, group = "git_ref")]
        tag: Option<String>,

        /// Git branch to install.
        #[arg(long, group = "git_ref")]
        branch: Option<String>,

        /// Git revision (commit SHA) to install.
        #[arg(long, group = "git_ref")]
        rev: Option<String>,

        /// Describe the installation without writing any files.
        #[arg(long)]
        dry_run: bool,
    },

    /// Package the current version of a component for distribution.
    Package {
        /// Component directory. Defaults to the current directory.
        dir: Option<PathBuf>,

        /// Bump the component version before packaging.
        /// If no value is given, prompts for the new version.
        #[arg(long, value_name = "VERSION")]
        bump: Option<Option<String>>,

        /// Describe the package without writing any files.
        #[arg(long)]
        dry_run: bool,
    },

    /// Generate a new component scaffold.
    Generate {
        /// Name of the component. Used as the tag stem and file names.
        name: String,

        /// Directory to create the component in. Defaults to ./components.
        #[arg(short, long)]
        dir: Option<PathBuf>,

        /// Create a flat component instead of a directory component.
        #[arg(long)]
        flat: bool,

        /// Do not create a JavaScript file.
        #[arg(long)]
        no_js: bool,

        /// Do not create a CSS file.
        #[arg(long)]
        no_css: bool,

        /// Create an island component with a minimal JS module.
        #[arg(long)]
        island: bool,

        /// Create a TypeScript file instead of JavaScript.
        #[arg(long)]
        ts: bool,

        /// Describe the scaffold without writing any files.
        #[arg(long)]
        dry_run: bool,
    },

    /// Clone a versioned component into an editable local fork.
    Clone {
        /// URL, local path, or git URL to the component.
        source: String,

        /// Directory to clone the component into. Defaults to ./components.
        #[arg(short, long)]
        dir: Option<PathBuf>,

        /// Local name for the cloned component.
        #[arg(short, long)]
        as_name: Option<String>,

        /// Path inside the git repository that contains the component.
        #[arg(long)]
        path: Option<String>,

        /// Git tag to clone.
        #[arg(long, group = "git_ref")]
        tag: Option<String>,

        /// Git branch to clone.
        #[arg(long, group = "git_ref")]
        branch: Option<String>,

        /// Git revision (commit SHA) to clone.
        #[arg(long, group = "git_ref")]
        rev: Option<String>,

        /// Describe the clone without writing any files.
        #[arg(long)]
        dry_run: bool,
    },

    /// Update an added component to the remote default or a pinned version.
    Update {
        /// Component path to update. Omit with `--all` to update every added component.
        path: Option<PathBuf>,

        /// Pin to a specific version instead of using the remote default.
        #[arg(short, long)]
        version: Option<String>,

        /// Change the tracked git tag.
        #[arg(long, group = "git_ref")]
        tag: Option<String>,

        /// Change the tracked git branch.
        #[arg(long, group = "git_ref")]
        branch: Option<String>,

        /// Change the tracked git revision.
        #[arg(long, group = "git_ref")]
        rev: Option<String>,

        /// Update all added components.
        #[arg(long)]
        all: bool,

        /// Overwrite a version whose local hash differs from the remote.
        #[arg(long)]
        force: bool,

        /// Skip the confirmation prompt.
        #[arg(short, long)]
        yes: bool,

        /// Describe the update without writing any files.
        #[arg(long)]
        dry_run: bool,

        /// Directory containing components. Defaults to ./components.
        #[arg(short, long)]
        dir: Option<PathBuf>,
    },

    /// Downgrade an added component to an explicit older version.
    Downgrade {
        /// Component path to downgrade.
        path: PathBuf,

        /// Version to downgrade to. Required.
        #[arg(short, long)]
        version: String,

        /// Change the tracked git tag.
        #[arg(long, group = "git_ref")]
        tag: Option<String>,

        /// Change the tracked git branch.
        #[arg(long, group = "git_ref")]
        branch: Option<String>,

        /// Change the tracked git revision.
        #[arg(long, group = "git_ref")]
        rev: Option<String>,

        /// Overwrite a version whose local hash differs from the remote.
        #[arg(long)]
        force: bool,

        /// Skip the confirmation prompt.
        #[arg(short, long)]
        yes: bool,

        /// Describe the downgrade without writing any files.
        #[arg(long)]
        dry_run: bool,

        /// Directory containing components. Defaults to ./components.
        #[arg(short, long)]
        dir: Option<PathBuf>,
    },
}

fn build_source_string(
    source: &str,
    path: Option<&str>,
    tag: Option<&str>,
    branch: Option<&str>,
    rev: Option<&str>,
) -> String {
    if !git::is_git_url(source) {
        return source.to_string();
    }

    let mut s = if source.starts_with("git+") {
        source.to_string()
    } else {
        format!("git+{source}")
    };

    let mut params = Vec::new();
    if let Some(path) = path {
        params.push(format!("path={}", git::url_encode(path)));
    }
    if let Some(tag) = tag {
        params.push(format!("tag={}", git::url_encode(tag)));
    } else if let Some(branch) = branch {
        params.push(format!("branch={}", git::url_encode(branch)));
    } else if let Some(rev) = rev {
        params.push(format!("rev={}", git::url_encode(rev)));
    }

    if !params.is_empty() {
        s.push('?');
        s.push_str(&params.join("&"));
    }

    s
}

fn git_ref_from_args(
    tag: Option<&str>,
    branch: Option<&str>,
    rev: Option<&str>,
) -> Option<git::GitRef> {
    if let Some(tag) = tag {
        return Some(git::GitRef::Tag(tag.to_string()));
    }
    if let Some(branch) = branch {
        return Some(git::GitRef::Branch(branch.to_string()));
    }
    rev.map(|r| git::GitRef::Rev(r.to_string()))
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let output = output::Output::from_json_flag(cli.json);

    match cli.command {
        Command::New { dir } => new::run(&dir, output),
        Command::Component { subcommand } => match subcommand {
            ComponentCommand::Add {
                source,
                dir,
                as_name,
                path,
                tag,
                branch,
                rev,
                dry_run,
            } => match dir::resolve_components_dir(dir.as_deref(), true, Path::new(".")) {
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
                    output.error(&err);
                    ExitCode::FAILURE
                }
            },
            ComponentCommand::Package { dir, bump, dry_run } => {
                let component_dir = dir::resolve_site_dir(dir.as_deref(), Path::new("."));
                package::run(&component_dir, bump, dry_run, output)
            }
            ComponentCommand::Generate {
                name,
                dir,
                flat,
                no_js,
                no_css,
                island,
                ts,
                dry_run,
            } => match dir::resolve_components_dir(dir.as_deref(), true, Path::new(".")) {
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
                    output.error(&err);
                    ExitCode::FAILURE
                }
            },
            ComponentCommand::Clone {
                source,
                dir,
                as_name,
                path,
                tag,
                branch,
                rev,
                dry_run,
            } => match dir::resolve_components_dir(dir.as_deref(), true, Path::new(".")) {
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
                    output.error(&err);
                    ExitCode::FAILURE
                }
            },
            ComponentCommand::Update {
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
            } => match dir::resolve_components_dir(dir.as_deref(), true, Path::new(".")) {
                Ok(components_dir) => {
                    let path_string = path.as_deref().map(|p| p.to_string_lossy().into_owned());
                    update::run_update(
                        path_string.as_deref(),
                        all,
                        &components_dir,
                        version.as_deref(),
                        git_ref_from_args(tag.as_deref(), branch.as_deref(), rev.as_deref()),
                        force,
                        yes,
                        dry_run,
                        output,
                    )
                }
                Err(err) => {
                    output.error(&err);
                    ExitCode::FAILURE
                }
            },
            ComponentCommand::Downgrade {
                path,
                version,
                tag,
                branch,
                rev,
                force,
                yes,
                dry_run,
                dir,
            } => match dir::resolve_components_dir(dir.as_deref(), true, Path::new(".")) {
                Ok(components_dir) => {
                    let path_string = path.to_string_lossy().into_owned();
                    update::run_downgrade(
                        &path_string,
                        &components_dir,
                        &version,
                        git_ref_from_args(tag.as_deref(), branch.as_deref(), rev.as_deref()),
                        force,
                        yes,
                        dry_run,
                        output,
                    )
                }
                Err(err) => {
                    output.error(&err);
                    ExitCode::FAILURE
                }
            },
        },
        Command::Check { dir } => {
            let dir = dir::resolve_site_dir(dir.as_deref(), Path::new("."));
            check::run(&dir, output)
        }
        Command::Test {
            components_dir,
            update,
            verify,
        } => match dir::resolve_components_dir(components_dir.as_deref(), false, Path::new(".")) {
            Ok(dir) => test_cmd::run(&dir, update, verify, output),
            Err(err) => {
                output.error(&err);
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
        Command::Dev { dir, port, open } => {
            let dir = dir::resolve_site_dir(dir.as_deref(), Path::new("."));
            dev::run(&dir, port, open, output)
        }
        #[cfg(feature = "server")]
        Command::Gallery {
            components_dir,
            port,
            open,
        } => match dir::resolve_components_dir(components_dir.as_deref(), false, Path::new(".")) {
            Ok(dir) => gallery::run(&dir, port, open, output),
            Err(err) => {
                output.error(&err);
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
        Command::Lsp => {
            insular_lsp::run_blocking();
            ExitCode::SUCCESS
        }
        #[cfg(feature = "email")]
        Command::Email {
            subcommand: EmailCommand::Render { file, props, out },
        } => email_cmd::run_render(file.as_path(), props.as_deref(), out.as_deref(), output),
    }
}
