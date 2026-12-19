//! Shell completion script generation.

use std::io;
use std::process::ExitCode;

use clap::CommandFactory;
use clap_complete::{Shell, generate};

use crate::output::Output;

/// Run the completions generator.
pub fn run(shell: Shell, _output: Output) -> ExitCode {
    let mut cmd = crate::cli::Cli::command();
    let mut writer = io::stdout().lock();
    let name = cmd.get_name().to_string();

    generate(shell, &mut cmd, name, &mut writer);
    ExitCode::SUCCESS
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)] // Tests fail fast by panicking; production paths deny both lints.
mod tests {
    use super::*;

    #[test]
    fn generates_bash_completions() {
        let mut cmd = crate::cli::Cli::command();
        let mut buf = Vec::new();
        generate(Shell::Bash, &mut cmd, "insular".to_string(), &mut buf);
        let script = String::from_utf8(buf).unwrap();
        assert!(script.contains("insular"));
        assert!(script.contains("complete"));
    }

    #[test]
    fn generates_zsh_completions() {
        let mut cmd = crate::cli::Cli::command();
        let mut buf = Vec::new();
        generate(Shell::Zsh, &mut cmd, "insular".to_string(), &mut buf);
        let script = String::from_utf8(buf).unwrap();
        assert!(script.contains("insular"));
        assert!(script.contains("#compdef"));
    }

    #[test]
    fn generates_fish_completions() {
        let mut cmd = crate::cli::Cli::command();
        let mut buf = Vec::new();
        generate(Shell::Fish, &mut cmd, "insular".to_string(), &mut buf);
        let script = String::from_utf8(buf).unwrap();
        assert!(script.contains("insular"));
        assert!(script.contains("complete"));
    }

    #[test]
    fn run_writes_completions() {
        assert_eq!(run(Shell::Bash, Output::Text), ExitCode::SUCCESS);
    }
}
