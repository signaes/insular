//! Pending snapshot discovery for status reports.

use std::path::Path;

use insular::site::{components, test_runner};

use crate::error::CliError;

use super::PendingSnapshot;
use super::report::relative_to;

pub(super) fn pending_snapshots(
    components_dir: &Path,
    entries: &[components::ComponentEntry],
) -> Result<Vec<PendingSnapshot>, CliError> {
    let mut pending = Vec::new();

    for entry in entries {
        let fixtures = test_runner::discover_fixtures(components_dir, entry)
            .map_err(|err| CliError::message(err.to_string()))?;

        let template = match insular_core::Template::parse_file(&entry.html_path) {
            Ok(t) => t,
            Err(err) => {
                return Err(CliError::message(format!(
                    "cannot parse {}: {}",
                    entry.html_path.display(),
                    err.diagnostics
                        .into_iter()
                        .map(|d| d.message)
                        .collect::<Vec<_>>()
                        .join("; ")
                )));
            }
        };

        for fixture in fixtures {
            if !fixture.html_snapshot_path.is_file() {
                pending.push(PendingSnapshot {
                    component: entry.name.clone(),
                    fixture: fixture.name.clone(),
                    kind: "html",
                    path: relative_to(components_dir, &fixture.html_snapshot_path),
                });
            }

            if js_snapshot_pending(&fixture) {
                pending.push(PendingSnapshot {
                    component: entry.name.clone(),
                    fixture: fixture.name.clone(),
                    kind: "js",
                    path: relative_to(components_dir, &fixture.js_snapshot_path),
                });
            }

            let rendered = template.render(&fixture.props, &fixture.slots);
            let salt_usage = insular::site::salt_assets::collect_usage(&rendered);

            if salt_snapshot_pending(&salt_usage, &fixture) {
                pending.push(PendingSnapshot {
                    component: entry.name.clone(),
                    fixture: fixture.name.clone(),
                    kind: "salt",
                    path: relative_to(components_dir, &fixture.salt_snapshot_path),
                });
            }
        }
    }

    Ok(pending)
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
