//! The `insular health` command.
//!
//! Runs a battery of diagnostic checks against a project and reports
//! structural, parse, build, lock, and snapshot health. Exits non-zero when
//! any check reports an error.

use std::path::Path;
use std::process::ExitCode;

use insular::site::{components, config, test_runner};
use serde::Serialize;

use crate::lock::{LOCK_FILE_NAME, LockFile};
use crate::output::Output;

/// Status of a single health check.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
enum CheckStatus {
    /// Everything is fine.
    Ok,

    /// Not a failure, but worth noting (e.g. pending snapshots).
    Warning,

    /// A problem that causes `health` to exit non-zero.
    Error,
}

/// One named check in the health report.
#[derive(Serialize)]
struct HealthCheck {
    name: &'static str,
    status: CheckStatus,
    message: String,
    details: Vec<String>,
}

/// Structured output for `insular health`.
#[derive(Serialize)]
struct HealthResult {
    ok: bool,
    root: String,
    checks: Vec<HealthCheck>,
}

/// Run `insular health` against a directory.
pub fn run(dir: &Path, output: Output) -> ExitCode {
    match check_health(dir) {
        Ok(result) => {
            let text = format_health(&result);
            output.print(&text, &result);
            if result.ok {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        Err(err) => {
            output.error(&err);
            ExitCode::FAILURE
        }
    }
}

fn check_health(dir: &Path) -> Result<HealthResult, String> {
    let root = std::fs::canonicalize(dir)
        .map_err(|err| format!("cannot resolve `{}`: {err}", dir.display()))?;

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

    if let Some((ref entries, ref dir)) = component_count {
        let mut parse_errors = Vec::new();
        for entry in entries {
            if let Err(err) = insular_core::Template::parse_file(&entry.html_path) {
                parse_errors.push(format!(
                    "{}: {}",
                    entry.html_path.display(),
                    err.diagnostics
                        .into_iter()
                        .map(|d| d.message)
                        .collect::<Vec<_>>()
                        .join("; ")
                ));
            }
        }

        if parse_errors.is_empty() {
            checks.push(HealthCheck {
                name: "component parse",
                status: CheckStatus::Ok,
                message: "all component templates parse cleanly".to_string(),
                details: Vec::new(),
            });
        } else {
            checks.push(HealthCheck {
                name: "component parse",
                status: CheckStatus::Error,
                message: format!("{} component(s) failed to parse", parse_errors.len()),
                details: parse_errors,
            });
        }

        let mut pending = Vec::new();
        for entry in entries {
            if let Ok(fixtures) = test_runner::discover_fixtures(dir, entry) {
                let template = insular_core::Template::parse_file(&entry.html_path).ok();
                for fixture in fixtures {
                    if !fixture.html_snapshot_path.is_file() {
                        pending.push(format!(
                            "{}/{} (html): {}",
                            entry.name,
                            fixture.name,
                            relative_to(&root, &fixture.html_snapshot_path)
                        ));
                    }
                    if fixture.js && !fixture.js_snapshot_path.is_file() {
                        pending.push(format!(
                            "{}/{} (js): {}",
                            entry.name,
                            fixture.name,
                            relative_to(&root, &fixture.js_snapshot_path)
                        ));
                    }
                    if let Some(ref t) = template {
                        let rendered = t.render(&fixture.props, &fixture.slots);
                        let salt_usage = insular::site::salt_assets::collect_usage(&rendered);
                        if !salt_usage.is_empty() && !fixture.salt_snapshot_path.is_file() {
                            pending.push(format!(
                                "{}/{} (salt): {}",
                                entry.name,
                                fixture.name,
                                relative_to(&root, &fixture.salt_snapshot_path)
                            ));
                        }
                    }
                }
            }
        }

        if pending.is_empty() {
            checks.push(HealthCheck {
                name: "snapshot status",
                status: CheckStatus::Ok,
                message: "no pending snapshots".to_string(),
                details: Vec::new(),
            });
        } else {
            checks.push(HealthCheck {
                name: "snapshot status",
                status: CheckStatus::Warning,
                message: format!("{} pending snapshot(s)", pending.len()),
                details: pending,
            });
        }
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

fn format_health(result: &HealthResult) -> String {
    let mut lines = Vec::new();
    lines.push(format!("Health check for {}\n", result.root));

    for check in &result.checks {
        let icon = match check.status {
            CheckStatus::Ok => "ok",
            CheckStatus::Warning => "warning",
            CheckStatus::Error => "error",
        };
        lines.push(format!("{} {}: {}", icon, check.name, check.message));
        for detail in &check.details {
            lines.push(format!("  - {detail}"));
        }
    }

    lines.join("\n")
}

fn relative_to(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_dir() -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("insular-health-{n}"));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn write_file(path: &Path, content: &str) {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        std::fs::write(path, content).unwrap();
    }

    #[test]
    fn health_reports_ok_for_minimal_site() {
        let dir = temp_dir();
        write_file(&dir.join("insular.json"), "{}");
        write_file(&dir.join("pages/index.html"), "<h1>Hi</h1>");
        write_file(&dir.join("layouts/base.html"), "<main><slot></slot></main>");

        let result = check_health(&dir).unwrap();
        assert!(result.ok);
        assert!(
            result
                .checks
                .iter()
                .any(|c| c.name == "project structure" && c.status == CheckStatus::Ok)
        );
        assert!(
            result
                .checks
                .iter()
                .any(|c| c.name == "build readiness" && c.status == CheckStatus::Ok)
        );
    }

    #[test]
    fn health_reports_error_for_broken_config() {
        let dir = temp_dir();
        write_file(&dir.join("insular.json"), "not json");

        let result = check_health(&dir).unwrap();
        assert!(!result.ok);
        assert!(
            result
                .checks
                .iter()
                .any(|c| c.name == "project structure" && c.status == CheckStatus::Error)
        );
    }

    #[test]
    fn health_reports_error_for_unparseable_component() {
        let dir = temp_dir();
        write_file(&dir.join("insular.json"), "{}");
        write_file(&dir.join("pages/index.html"), "<h1>Hi</h1>");
        write_file(&dir.join("components/bad/bad.html"), "<button :else>");

        let result = check_health(&dir).unwrap();
        assert!(!result.ok);
        let parse_check = result
            .checks
            .iter()
            .find(|c| c.name == "component parse")
            .unwrap();
        assert_eq!(parse_check.status, CheckStatus::Error);
        assert!(parse_check.details.iter().any(|d| d.contains(":else")));
    }

    #[test]
    fn health_reports_warning_for_pending_snapshots() {
        let dir = temp_dir();
        write_file(&dir.join("insular.json"), "{}");
        write_file(&dir.join("pages/index.html"), "<h1>Hi</h1>");
        write_file(
            &dir.join("components/button/button.html"),
            "<button>Hi</button>",
        );
        write_file(
            &dir.join("components/button/tests/default.test.json"),
            r#"{"props":{},"js":false}"#,
        );

        let result = check_health(&dir).unwrap();
        let snapshot_check = result
            .checks
            .iter()
            .find(|c| c.name == "snapshot status")
            .unwrap();
        assert_eq!(snapshot_check.status, CheckStatus::Warning);
        assert!(
            snapshot_check
                .details
                .iter()
                .any(|d| d.contains("button/default"))
        );
    }

    #[test]
    fn health_reports_error_for_broken_lock() {
        let dir = temp_dir();
        write_file(&dir.join("insular.json"), "{}");
        write_file(&dir.join("pages/index.html"), "<h1>Hi</h1>");
        write_file(&dir.join("components/insular.lock.json"), "not json");

        let result = check_health(&dir).unwrap();
        assert!(!result.ok);
        let lock_check = result
            .checks
            .iter()
            .find(|c| c.name == "lock consistency")
            .unwrap();
        assert_eq!(lock_check.status, CheckStatus::Error);
    }
}
