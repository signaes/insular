//! Component parse and snapshot health checks.

use std::path::Path;

use insular::site::{components, test_runner};

use super::report::relative_to;
use super::{CheckStatus, HealthCheck};

pub(super) fn check_component_health(
    checks: &mut Vec<HealthCheck>,
    entries: &[components::ComponentEntry],
    dir: &Path,
    root: &Path,
) {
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
        let Ok(fixtures) = test_runner::discover_fixtures(dir, entry) else {
            continue;
        };
        let template = insular_core::Template::parse_file(&entry.html_path).ok();

        for fixture in fixtures {
            if !fixture.html_snapshot_path.is_file() {
                pending.push(format!(
                    "{}/{} (html): {}",
                    entry.name,
                    fixture.name,
                    relative_to(root, &fixture.html_snapshot_path)
                ));
            }

            if js_snapshot_pending(&fixture) {
                pending.push(format!(
                    "{}/{} (js): {}",
                    entry.name,
                    fixture.name,
                    relative_to(root, &fixture.js_snapshot_path)
                ));
            }

            let Some(ref t) = template else {
                continue;
            };
            let rendered = t.render(&fixture.props, &fixture.slots);
            let salt_usage = insular::site::salt_assets::collect_usage(&rendered);

            if salt_snapshot_pending(&salt_usage, &fixture) {
                pending.push(format!(
                    "{}/{} (salt): {}",
                    entry.name,
                    fixture.name,
                    relative_to(root, &fixture.salt_snapshot_path)
                ));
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

fn js_snapshot_pending(fixture: &test_runner::Fixture) -> bool {
    fixture.js && !fixture.js_snapshot_path.is_file()
}

fn salt_snapshot_pending(
    salt_usage: &insular::site::salt_assets::SaltUsage,
    fixture: &test_runner::Fixture,
) -> bool {
    !salt_usage.is_empty() && !fixture.salt_snapshot_path.is_file()
}
