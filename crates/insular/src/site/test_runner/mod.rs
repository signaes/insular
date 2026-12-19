//! Component snapshot testing for the `insular test` command.
//!
//! Fixtures live next to components:
//!
//! - Directory component `components/button/button.html`:
//!   `components/button/tests/<name>.test.json` plus
//!   `components/button/tests/<name>.snapshot.{html,js}`.
//!
//! - Flat component `components/card.html`:
//!   `components/tests/card/<name>.test.json` plus
//!   `components/tests/card/<name>.snapshot.{html,js}`.
//!
//! The fixture JSON contains `props` and optional `slots.default` /
//! `slots.named` strings, which are parsed as templates and rendered with the
//! fixture props before being passed to the component under test.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use insular_core::{Props, Slots, Template, Value};

mod discover;
mod error;
mod run;
mod snapshots;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
// Tests fail fast by panicking; production paths deny both lints.
mod tests;
mod types;

pub use self::discover::discover_fixtures;
pub use self::error::TestRunnerError;
pub use self::run::{run, run_with_options};
pub use self::types::{Created, Failure, Fixture, RunOptions, RunResult, SnapshotOutcome};
