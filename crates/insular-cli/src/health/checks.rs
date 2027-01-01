//! Top-level health check aggregation.

use std::path::Path;

use crate::error::CliError;
use crate::lock::{LOCK_FILE_NAME, LockFile};
use insular::site::{components, config};

use super::components::check_component_health;
use super::{CheckStatus, HealthCheck, HealthResult};

pub(super) fn check_health(dir: &Path, home: Option<&Path>) -> Result<HealthResult, CliError> {
    let root = std::fs::canonicalize(dir)
        .map_err(|err| CliError::io(format!("cannot resolve `{}`", dir.display()), err))?;

    let mut checks = Vec::new();

    let config = match config::load(&root) {
        Ok(cfg) => {
            checks.push(HealthCheck {
                name: "project structure",
                status: CheckStatus::Ok,
                message: format!("config loaded; out dir is `{}`", cfg.out.display()),
                details: Vec::new(),
            });
            Some(cfg)
        }
        Err(err) => {
            checks.push(HealthCheck {
                name: "project structure",
                status: CheckStatus::Error,
                message: format!("cannot load insular.json: {err}"),
                details: Vec::new(),
            });
            None
        }
    };

    let components_dir = root.join("components");
    let component_count = if components_dir.is_dir() {
        let entries = components::discover(&components_dir);
        let count = entries.len();
        checks.push(HealthCheck {
            name: "components directory",
            status: CheckStatus::Ok,
            message: format!("found {count} component(s) in components/"),
            details: entries.iter().map(|e| e.name.clone()).collect(),
        });
        Some((entries, components_dir.clone()))
    } else {
        checks.push(HealthCheck {
            name: "components directory",
            status: CheckStatus::Warning,
            message: "components/ directory not found".to_string(),
            details: Vec::new(),
        });
        None
    };

    if let Some((entries, dir)) = component_count {
        check_component_health(&mut checks, &entries, &dir, &root);
    }

    let lock_path = components_dir.join(LOCK_FILE_NAME);

    match LockFile::load(&lock_path) {
        Ok(lock) => {
            if lock.components.is_empty() {
                checks.push(HealthCheck {
                    name: "lock consistency",
                    status: CheckStatus::Ok,
                    message: "no lock file; no installed components".to_string(),
                    details: Vec::new(),
                });
            } else {
                checks.push(HealthCheck {
                    name: "lock consistency",
                    status: CheckStatus::Ok,
                    message: format!("{} installed component(s)", lock.components.len()),
                    details: lock
                        .components
                        .values()
                        .map(|e| format!("{}@{} from {}", e.name, e.version, e.source))
                        .collect(),
                });
            }
        }
        Err(err) => {
            checks.push(HealthCheck {
                name: "lock consistency",
                status: CheckStatus::Error,
                message: format!("cannot parse lock file: {err}"),
                details: Vec::new(),
            });
        }
    }

    let build_check = if let Some(ref cfg) = config {
        match insular::Site::load(&root) {
            Ok(site) => {
                let options = insular::BuildOptions {
                    out: Some(cfg.out.clone()),
                    clean: true,
                    dry_run: true,
                    home: home.map(Path::to_path_buf),
                };

                match site.build(&options) {
                    Ok(report) => HealthCheck {
                        name: "build readiness",
                        status: CheckStatus::Ok,
                        message: format!(
                            "dry-run build succeeded: {} page(s), {} asset(s), {} island(s)",
                            report.pages, report.assets, report.islands
                        ),
                        details: Vec::new(),
                    },
                    Err(err) => HealthCheck {
                        name: "build readiness",
                        status: CheckStatus::Error,
                        message: format!("dry-run build failed: {err}"),
                        details: Vec::new(),
                    },
                }
            }
            Err(err) => HealthCheck {
                name: "build readiness",
                status: CheckStatus::Error,
                message: format!("cannot load site: {err}"),
                details: Vec::new(),
            },
        }
    } else {
        HealthCheck {
            name: "build readiness",
            status: CheckStatus::Warning,
            message: "skipped because config could not be loaded".to_string(),
            details: Vec::new(),
        }
    };
    checks.push(build_check);

    let ok = checks.iter().all(|c| c.status != CheckStatus::Error);

    Ok(HealthResult {
        ok,
        root: root.display().to_string(),
        checks,
    })
}
