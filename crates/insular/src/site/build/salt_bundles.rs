//! Salt bundle planning and writing.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use insular_core::Diagnostic;

use super::SiteError;
use super::output::insert_output_path;
use crate::site::salt_assets::{self, SaltUsage};

pub(super) type SaltBundles = BTreeMap<String, (PathBuf, SaltUsage)>;

pub(super) fn plan_salt_bundles(
    out: &Path,
    page_salt: &[SaltUsage],
    any_salt: bool,
    output_paths: &mut BTreeSet<PathBuf>,
    diagnostics: &mut Vec<Diagnostic>,
) -> SaltBundles {
    let mut salt_bundles: SaltBundles = BTreeMap::new();
    let salt_usages: &[SaltUsage] = if any_salt { page_salt } else { &[] };

    for salt in salt_usages {
        if salt.is_empty() {
            continue;
        }
        let hash = salt.hash();

        if salt_bundles.contains_key(&hash) {
            continue;
        }
        let name = salt_assets::bundle_name(salt);
        let path = out.join(&name);

        if !insert_output_path(output_paths, &path) {
            diagnostics.push(Diagnostic::new(
                Path::new(&name),
                1,
                1,
                format!("output collision at `{}`", path.display()),
            ));
            continue;
        }
        salt_bundles.insert(hash, (path, salt.clone()));
    }

    salt_bundles
}

pub(super) fn write_salt_bundles(bundles: &SaltBundles) -> Result<(), SiteError> {
    for (path, usage) in bundles.values() {
        let bundle = salt_assets::generate_bundle(usage);
        std::fs::write(path, bundle)
            .map_err(|err| SiteError::Io(format!("cannot write salt bundle: {err}")))?;
    }

    Ok(())
}
