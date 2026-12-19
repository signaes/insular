use super::*;

pub(super) fn logical_url_for(base_relative: &Path, width: Option<u32>, format: &str) -> String {
    let stem = base_relative
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("image");
    let dir = base_relative
        .parent()
        .and_then(|p| {
            let s = posix_path(p);

            if s.is_empty() { None } else { Some(s) }
        })
        .unwrap_or_default();

    let prefix = if dir.is_empty() {
        "/static/images".to_string()
    } else {
        format!("/static/images/{dir}")
    };

    match width {
        Some(w) => format!("{prefix}/{stem}.{w}.{format}"),
        None => format!("{prefix}/{stem}.{format}"),
    }
}

pub(super) fn default_format_for_path(path: &Path) -> &str {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    if ALPHA_EXTENSIONS.contains(&ext.as_str()) {
        "png"
    } else {
        "jpg"
    }
}

pub(super) fn is_dotfile(path: &Path) -> bool {
    path.components()
        .any(|c| c.as_os_str().to_str().is_some_and(is_dot_segment))
}

fn is_dot_segment(segment: &str) -> bool {
    segment.starts_with('.') && segment != "." && segment != ".."
}
