//! Initial and on-demand site builds for the dev server.

use std::path::Path;
use std::sync::Arc;

use insular::{BuildOptions, Site};
use tokio::sync::RwLock;

use crate::error::CliError;
use crate::output::Output;

use super::DevState;

pub(super) async fn initial_build(
    state: &Arc<RwLock<DevState>>,
    output: Output,
) -> Result<(), CliError> {
    let (dir, out) = {
        let s = state.read().await;
        (s.dir.clone(), s.out.clone())
    };

    match build(&dir, &out).await {
        Ok(report) => {
            output.print_text(&format!(
                "Built {} page(s), {} asset(s), {} island(s) → {}",
                report.pages,
                report.assets,
                report.islands,
                report.out.display()
            ));
            Ok(())
        }
        Err(err) => {
            let mut s = state.write().await;
            s.last_error = Some(err.to_string());
            Err(err)
        }
    }
}

pub(super) async fn build(dir: &Path, out: &Path) -> Result<insular::BuildReport, CliError> {
    let site = Site::load(dir)?;
    let options = BuildOptions {
        out: Some(out.strip_prefix(dir).unwrap_or(out).to_path_buf()),
        clean: true,
        dry_run: false,
    };

    site.build(&options).map_err(|err| match err {
        insular::SiteError::Diagnostics(diagnostics) => CliError::message(
            diagnostics
                .iter()
                .map(|d| {
                    format!(
                        "{}:{}:{}: {}",
                        d.path.display(),
                        d.line,
                        d.column,
                        d.message
                    )
                })
                .collect::<Vec<_>>()
                .join("\n"),
        ),
        err => CliError::from(err),
    })
}
