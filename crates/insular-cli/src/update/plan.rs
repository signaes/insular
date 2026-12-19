//! Shared update/downgrade kinds, result shapes, and confirmation UI.

use serde::Serialize;

use crate::error::CliError;
use crate::output::Output;

/// Kind of lifecycle mutation being performed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    /// Move to a newer or default version.
    Update,

    /// Move to an explicit older version.
    Downgrade,
}

impl Kind {
    pub(super) fn verb(self) -> &'static str {
        match self {
            Self::Update => "update",
            Self::Downgrade => "downgrade",
        }
    }

    pub(super) fn past(self) -> &'static str {
        match self {
            Self::Update => "Updated",
            Self::Downgrade => "Downgraded",
        }
    }
}

/// Structured output for a completed update or downgrade.
#[derive(Serialize)]
pub(super) struct UpdateResult {
    pub(super) ok: bool,
    pub(super) name: String,
    pub(super) from_version: String,
    pub(super) to_version: String,
    pub(super) source: String,
    pub(super) removed: Vec<String>,
}

/// One row in the update/downgrade plan.
#[derive(Clone, Serialize)]
pub(super) struct PlanEntry {
    pub(super) name: String,
    pub(super) current_version: String,
    pub(super) target_version: String,
    pub(super) source: String,
}

/// Structured output for a dry-run plan.
#[derive(Serialize)]
struct PlanResult {
    ok: bool,
    kind: String,
    changes: Vec<PlanEntry>,
}

pub(super) type ConfirmFn = fn(&[PlanEntry], Kind) -> Result<(), CliError>;

pub(super) fn confirm_plan(plans: &[PlanEntry], kind: Kind) -> Result<(), CliError> {
    let stdin = std::io::stdin();
    let stderr = std::io::stderr();
    confirm_plan_with(plans, kind, &mut stdin.lock(), &mut stderr.lock())
}

pub(super) fn confirm_plan_with(
    plans: &[PlanEntry],
    kind: Kind,
    reader: &mut dyn std::io::BufRead,
    writer: &mut dyn std::io::Write,
) -> Result<(), CliError> {
    writeln!(writer, "Will {}:", kind.verb())
        .map_err(|err| CliError::io("cannot write confirmation", err))?;

    for plan in plans {
        writeln!(
            writer,
            "  {}  {} → {}  ({})",
            plan.name, plan.current_version, plan.target_version, plan.source
        )
        .map_err(|err| CliError::io("cannot write confirmation", err))?;
    }
    write!(writer, "Proceed? [y/N] ")
        .map_err(|err| CliError::io("cannot write confirmation", err))?;
    writer
        .flush()
        .map_err(|err| CliError::io("cannot flush confirmation", err))?;

    let mut input = String::new();
    reader
        .read_line(&mut input)
        .map_err(|err| CliError::io("cannot read confirmation", err))?;

    let trimmed = input.trim().to_lowercase();

    if !is_confirmation(&trimmed) {
        return Err(CliError::message("cancelled"));
    }

    Ok(())
}

pub(super) fn is_confirmation(input: &str) -> bool {
    input == "y" || input == "yes"
}

pub(super) fn print_plan(plans: &[PlanEntry], kind: Kind, out: Output) {
    out.print(
        &format!("Would {} {} component(s)", kind.verb(), plans.len()),
        &PlanResult {
            ok: true,
            kind: kind.verb().to_string(),
            changes: plans.to_vec(),
        },
    );
}
