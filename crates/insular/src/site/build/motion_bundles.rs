//! Motion bundle planning and writing.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use insular_core::Diagnostic;

use super::SiteError;
use super::output::insert_output_path;
use crate::site::motion_assets::{self, MotionStyles, MotionUsage};

pub(super) type MotionBundles = BTreeMap<String, (PathBuf, MotionUsage)>;
pub(super) type MotionStyleBundles = BTreeMap<String, (PathBuf, MotionStyles)>;

pub(super) fn plan_motion_bundles(
    out: &Path,
    page_motion: &[MotionUsage],
    any_motion: bool,
    output_paths: &mut BTreeSet<PathBuf>,
    diagnostics: &mut Vec<Diagnostic>,
) -> MotionBundles {
    let mut bundles: MotionBundles = BTreeMap::new();
    let usages: &[MotionUsage] = if any_motion { page_motion } else { &[] };

    for motion in usages {
        if motion.is_empty() {
            continue;
        }
        let hash = motion.hash();

        if bundles.contains_key(&hash) {
            continue;
        }
        let name = motion_assets::bundle_name(motion);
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
        bundles.insert(hash, (path, motion.clone()));
    }

    bundles
}

pub(super) fn write_motion_bundles(bundles: &MotionBundles) -> Result<(), SiteError> {
    for (path, usage) in bundles.values() {
        let bundle = motion_assets::generate_bundle(usage);
        std::fs::write(path, bundle)
            .map_err(|err| SiteError::Io(format!("cannot write motion bundle: {err}")))?;
    }

    Ok(())
}

pub(super) fn plan_motion_style_bundles(
    out: &Path,
    page_styles: &[MotionStyles],
    output_paths: &mut BTreeSet<PathBuf>,
    diagnostics: &mut Vec<Diagnostic>,
) -> MotionStyleBundles {
    let mut bundles: MotionStyleBundles = BTreeMap::new();

    for styles in page_styles {
        if styles.is_empty() {
            continue;
        }

        let hash = styles.hash();

        if bundles.contains_key(&hash) {
            continue;
        }

        let name = motion_assets::styles_name(styles);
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

        bundles.insert(hash, (path, styles.clone()));
    }

    bundles
}

pub(super) fn write_motion_style_bundles(bundles: &MotionStyleBundles) -> Result<(), SiteError> {
    for (path, styles) in bundles.values() {
        std::fs::write(path, styles.css())
            .map_err(|err| SiteError::Io(format!("cannot write motion stylesheet: {err}")))?;
    }

    Ok(())
}
