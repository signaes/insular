//! Clap command-line surface and dispatch entry point.

use std::path::PathBuf;
use std::process::ExitCode;

use clap::{Parser, Subcommand};
use clap_complete::Shell;

use crate::output::Output;

mod args;
mod dispatch;

#[cfg(feature = "email")]
use args::EmailCommand;
use args::{ComponentCommand, ConvertCommand};

/// The `insular` static-site generator.
#[derive(Parser)]
#[command(name = "insular", version, about = "HTML components and static sites")]
pub(crate) struct Cli {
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

        /// Run the repository CSS static checks (tokens, OKLCH, contrast, print).
        #[arg(long)]
        css: bool,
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

        /// Build and watch for changes without serving over HTTP.
        #[arg(long)]
        no_serve: bool,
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

/// Parse the command line and dispatch the selected command.
pub(crate) fn run() -> ExitCode {
    let cli = Cli::parse();
    let output = Output::from_json_flag(cli.json);
    dispatch::run(cli.command, output)
}

#[cfg(all(test, feature = "email"))]
#[allow(clippy::unwrap_used, clippy::expect_used)] // Tests fail fast by panicking; production paths deny both lints.
mod email_tests {
    use super::*;

    #[test]
    fn email_command_parses_render_and_types() {
        let cli = Cli::try_parse_from([
            "insular",
            "email",
            "render",
            "emails/welcome.tsx",
            "--props",
            r#"{"name":"Ada"}"#,
            "--out",
            "dist/welcome.html",
        ])
        .unwrap();
        assert!(matches!(
            cli.command,
            Command::Email {
                subcommand: EmailCommand::Render {
                    ref file,
                    ref props,
                    ref out,
                }
            } if file.as_path() == std::path::Path::new("emails/welcome.tsx")
                && props.as_deref() == Some(r#"{"name":"Ada"}"#)
                && out.as_deref() == Some(std::path::Path::new("dist/welcome.html"))
        ));

        let cli =
            Cli::try_parse_from(["insular", "email", "types", "--out", ".insular/email.d.ts"])
                .unwrap();
        assert!(matches!(
            cli.command,
            Command::Email {
                subcommand: EmailCommand::Types { ref out }
            } if out.as_deref() == Some(std::path::Path::new(".insular/email.d.ts"))
        ));
    }
}

#[cfg(all(test, feature = "server"))]
#[allow(clippy::unwrap_used, clippy::expect_used)] // Tests fail fast by panicking; production paths deny both lints.
mod tests {
    use super::*;

    #[test]
    fn dev_parses_with_defaults_without_no_serve() {
        let cli = Cli::try_parse_from(["insular", "dev", "site"]).unwrap();
        assert!(matches!(
            cli.command,
            Command::Dev {
                ref dir,
                port: 4000,
                open: false,
                no_serve: false,
            } if dir.as_deref() == Some(std::path::Path::new("site"))
        ));
    }

    #[test]
    fn dev_parses_no_serve_flag() {
        let cli = Cli::try_parse_from(["insular", "dev", "--no-serve", "site"]).unwrap();
        assert!(matches!(
            cli.command,
            Command::Dev {
                ref dir,
                port: 4000,
                open: false,
                no_serve: true,
            } if dir.as_deref() == Some(std::path::Path::new("site"))
        ));
    }
}
