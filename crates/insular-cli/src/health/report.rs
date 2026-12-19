//! Human-readable formatting for health reports.

use std::path::Path;

use super::{CheckStatus, HealthResult};

pub(super) fn format_health(result: &HealthResult) -> String {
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

pub(super) fn relative_to(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}
