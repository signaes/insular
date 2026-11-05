//! The `insular build` command.

use std::path::Path;
use std::process::ExitCode;

use insular::{BuildOptions, Site};

use crate::diagnostic;

/// Run `insular build` against a directory.
pub fn run(dir: &Path, out: Option<std::path::PathBuf>, clean: bool) -> ExitCode {
    let site = match Site::load(dir) {
        Ok(site) => site,
        Err(err) => {
            eprintln!("error: {err}");
            return ExitCode::FAILURE;
        }
    };

    let options = BuildOptions { out, clean };

    match site.build(&options) {
        Ok(report) => {
            println!(
                "Built {} page(s), {} asset(s), {} island(s) → {}",
                report.pages,
                report.assets,
                report.islands,
                report.out.display()
            );
            ExitCode::SUCCESS
        }
        Err(insular::SiteError::Diagnostics(diagnostics)) => {
            for diagnostic in &diagnostics {
                diagnostic::print(diagnostic, dir);
            }
            ExitCode::FAILURE
        }
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::FAILURE
        }
    }
}
