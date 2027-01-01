//! Process environment read once at the CLI edge.

use std::path::PathBuf;

/// Read the user's home directory from `HOME` once per command invocation.
///
/// Library calls take the resulting path explicitly so build validation never
/// looks up the environment mid-computation.
pub(crate) fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn home_dir_matches_the_home_variable() {
        assert_eq!(home_dir(), std::env::var_os("HOME").map(PathBuf::from));
    }
}
