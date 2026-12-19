use super::*;

/// Extract the YAML front matter from a `DESIGN.md` source.
///
/// Front matter is delimited by `---` at the very start of the file and a
/// closing `---`. The returned string does not include the delimiters.
pub(super) fn extract_front_matter(source: &str) -> Result<String, DesignError> {
    let range = front_matter_range(source).ok_or_else(|| {
        DesignError::FrontMatter("DESIGN.md has no valid YAML front matter".to_string())
    })?;
    Ok(source[range.0..range.1].to_string())
}

/// Locate the byte range of the YAML front matter content in `source`.
///
/// Returns `Some((start, end))` where `start` and `end` are byte offsets of
/// the content between the opening and closing `---` delimiters. Returns
/// `None` if there is no front matter. The delimiters themselves are not
/// included in the range.
pub fn front_matter_range(source: &str) -> Option<(usize, usize)> {
    if !source.starts_with("---") {
        return None;
    }
    let after_open = source.find('\n').map(|i| i + 1)?;
    let close = source[after_open..].find("\n---")?;
    Some((after_open, after_open + close))
}
