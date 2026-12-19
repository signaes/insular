use super::*;

pub(crate) fn hashed_path(relative: &Path, hash: &str) -> PathBuf {
    let mut result = PathBuf::new();

    for component in relative.parent().unwrap_or(Path::new("")).components() {
        result.push(component.as_os_str());
    }
    let file_name = relative
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("asset");
    let hashed_name = match (
        relative.file_stem().and_then(|s| s.to_str()),
        relative.extension().and_then(|s| s.to_str()),
    ) {
        (Some(stem), Some(ext)) => format!("{stem}.{hash}.{ext}"),
        (Some(stem), None) => format!("{stem}.{hash}"),
        _ => format!("{file_name}.{hash}"),
    };
    result.push(hashed_name);
    result
}

pub(crate) fn content_hash(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    // 16 hex characters give 64 bits of the digest, enough for cache busting
    // while keeping URLs short.
    hex_encode(&digest[..8])
}

fn hex_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);

    for byte in bytes {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

pub(crate) fn posix_path(path: &Path) -> String {
    path.components()
        .map(|c| c.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("/")
}

pub(crate) fn walk_sorted(dir: &Path) -> Vec<std::fs::DirEntry> {
    let mut entries = Vec::new();
    let mut stack = vec![dir.to_path_buf()];

    while let Some(current) = stack.pop() {
        let mut dir_entries: Vec<_> = std::fs::read_dir(&current)
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
            .collect();
        dir_entries.sort_by_key(|b| std::cmp::Reverse(b.path().clone()));

        for entry in dir_entries {
            let path = entry.path();

            if path.is_dir() {
                stack.push(path);
            } else {
                entries.push(entry);
            }
        }
    }

    entries.sort_by_key(|a| a.path().clone());
    entries
}
