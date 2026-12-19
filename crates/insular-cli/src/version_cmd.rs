//! Version reporting for the `insular` CLI.

use std::process::ExitCode;

use serde::Serialize;

use crate::output::Output;

/// Version information reported by `insular version`.
#[derive(Serialize)]
pub struct VersionInfo {
    /// Semantic version of the CLI.
    pub version: String,
}

/// Run the `version` command.
pub fn run(output: Output) -> ExitCode {
    let info = VersionInfo {
        version: env!("CARGO_PKG_VERSION").to_string(),
    };
    output.print(&format!("insular {}", info.version), &info);
    ExitCode::SUCCESS
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)] // Tests fail fast by panicking; production paths deny both lints.
mod tests {
    use super::*;

    #[test]
    fn version_matches_package_version() {
        let info = VersionInfo {
            version: env!("CARGO_PKG_VERSION").to_string(),
        };
        assert_eq!(info.version, env!("CARGO_PKG_VERSION"));
    }

    #[test]
    fn run_succeeds_in_text_and_json_modes() {
        assert_eq!(run(Output::Text), ExitCode::SUCCESS);
        assert_eq!(run(Output::Json), ExitCode::SUCCESS);
    }
}
