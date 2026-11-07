//! Shell completion script generation.

use std::io;
use std::process::ExitCode;

use clap::CommandFactory;
use clap_complete::{Shell, generate};

use crate::output::Output;

/// Run the completions generator.
pub fn run(shell: Shell, _output: Output) -> ExitCode {
    let mut cmd = crate::Cli::command();
    let mut writer = io::stdout().lock();
    let name = cmd.get_name().to_string();

    generate(shell, &mut cmd, name, &mut writer);
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_bash_completions() {
        let mut cmd = crate::Cli::command();
        let mut buf = Vec::new();
        generate(Shell::Bash, &mut cmd, "insular".to_string(), &mut buf);
        let script = String::from_utf8(buf).unwrap();
        assert!(script.contains("insular"));
        assert!(script.contains("complete"));
    }

    #[test]
    fn generates_zsh_completions() {
        let mut cmd = crate::Cli::command();
        let mut buf = Vec::new();
        generate(Shell::Zsh, &mut cmd, "insular".to_string(), &mut buf);
        let script = String::from_utf8(buf).unwrap();
        assert!(script.contains("insular"));
        assert!(script.contains("#compdef"));
    }

    #[test]
    fn generates_fish_completions() {
        let mut cmd = crate::Cli::command();
        let mut buf = Vec::new();
        generate(Shell::Fish, &mut cmd, "insular".to_string(), &mut buf);
        let script = String::from_utf8(buf).unwrap();
        assert!(script.contains("insular"));
        assert!(script.contains("complete"));
    }
}
