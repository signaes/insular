use super::*;

pub(super) fn asset_logical_url(
    path: &str,
    width: Option<u32>,
    format: Option<&str>,
) -> Option<String> {
    let trimmed = path.trim_start_matches('/').strip_prefix("images/")?;

    let p = Path::new(trimmed);
    let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or(trimmed);
    let dir = p
        .parent()
        .and_then(|parent| {
            let s = posix_path(parent);

            if s.is_empty() { None } else { Some(s) }
        })
        .unwrap_or_default();
    let default = default_image_format_for_path(trimmed);
    let ext = format.unwrap_or(default);

    let prefix = if dir.is_empty() {
        "/static/images".to_string()
    } else {
        format!("/static/images/{dir}")
    };

    Some(match width {
        Some(w) => format!("{prefix}/{stem}.{w}.{ext}"),
        None => format!("{prefix}/{stem}.{ext}"),
    })
}

fn default_image_format_for_path(path: &str) -> &str {
    let ext = Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    if is_png_family_extension(&ext) {
        "png"
    } else {
        "jpg"
    }
}

fn is_png_family_extension(ext: &str) -> bool {
    matches!(
        ext,
        "png" | "gif" | "webp" | "avif" | "bmp" | "tiff" | "tif"
    )
}

pub(super) fn is_component_asset_extension(ext: &str) -> bool {
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "svg"
            | "png"
            | "jpg"
            | "jpeg"
            | "gif"
            | "webp"
            | "avif"
            | "bmp"
            | "ico"
            | "woff"
            | "woff2"
            | "ttf"
            | "otf"
            | "eot"
    )
}

pub(super) fn component_logical_url(relative: &Path, source_ext: &str, output_ext: &str) -> String {
    let normalized = posix_path(relative);
    let without_prefix = normalized
        .strip_prefix("components/")
        .unwrap_or(&normalized);
    let stem = without_prefix
        .strip_suffix(&format!(".{source_ext}"))
        .unwrap_or(without_prefix);
    format!("/components/{stem}.{output_ext}")
}

pub(super) fn insert_hash_into_url(url: &str, ext: &str, hash: &str) -> String {
    let base = url.trim_end_matches(&format!(".{ext}"));
    format!("{base}.{hash}.{ext}")
}
