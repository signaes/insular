//! `insular component` subcommand arguments.

mod add;
mod clone;
mod downgrade;
mod generate;
mod package;
mod update;

use clap::Subcommand;

pub(crate) use add::AddArgs;
pub(crate) use clone::CloneArgs;
pub(crate) use downgrade::DowngradeArgs;
pub(crate) use generate::GenerateArgs;
pub(crate) use package::PackageArgs;
pub(crate) use update::UpdateArgs;

#[derive(Subcommand)]
pub(crate) enum ComponentCommand {
    /// Add a versioned component from a URL, local path, or git repository.
    Add(AddArgs),

    /// Package the current version of a component for distribution.
    Package(PackageArgs),

    /// Generate a new component scaffold.
    Generate(GenerateArgs),

    /// Clone a versioned component into an editable local fork.
    Clone(CloneArgs),

    /// Update an added component to the remote default or a pinned version.
    Update(UpdateArgs),

    /// Downgrade an added component to an explicit older version.
    Downgrade(DowngradeArgs),
}
