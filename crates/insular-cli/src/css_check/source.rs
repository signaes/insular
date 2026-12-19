//! Comment-stripped CSS source with byte-origin mapping for diagnostics.

/// CSS source with comments removed while retaining byte origins.
///
/// Offsets in the cleaned text map back to the original file so diagnostics
/// can report a real `file:line:col` even when comments were stripped.
pub(super) struct CleanSource<'a> {
    full_source: &'a str,
    base_offset: usize,
    source_len: usize,
    text: String,
    origins: Vec<usize>,
}

impl<'a> CleanSource<'a> {
    /// Clean `source` and map offsets back into `source` itself.
    pub(super) fn new(source: &'a str) -> Self {
        Self::with_base(source, source, 0)
    }

    /// Clean `source`, mapping offsets into `full_source` starting at
    /// `base_offset`. Used for embedded CSS extracted from a Rust source file.
    pub(super) fn with_base(source: &'a str, full_source: &'a str, base_offset: usize) -> Self {
        let bytes = source.as_bytes();
        let mut text = String::with_capacity(source.len());
        let mut origins = Vec::with_capacity(source.len());
        let mut i = 0;

        while i < bytes.len() {
            if bytes[i] == b'/'
                && bytes.get(i + 1) == Some(&b'*')
                && let Some(end) = find_bytes(bytes, i + 2, b"*/")
            {
                i = end + 2;
                continue;
            }

            let ch = source[i..].chars().next().unwrap_or('\0');
            let len = ch.len_utf8();
            text.push_str(&source[i..i + len]);

            for offset in 0..len {
                origins.push(i + offset);
            }

            i += len;
        }

        Self {
            full_source,
            base_offset,
            source_len: source.len(),
            text,
            origins,
        }
    }

    /// The comment-stripped CSS text.
    pub(super) fn text(&self) -> &str {
        &self.text
    }

    /// Original offset in the file for a byte index in the cleaned text.
    pub(super) fn file_offset(&self, clean_index: usize) -> usize {
        let local = self
            .origins
            .get(clean_index)
            .copied()
            .unwrap_or(self.source_len);
        self.base_offset + local
    }

    /// Line and column (1-based) in the full source for a clean byte index.
    pub(super) fn line_col(&self, clean_index: usize) -> (usize, usize) {
        line_col(self.full_source, self.file_offset(clean_index))
    }
}

/// Compute a 1-based line and column for a byte offset in `source`.
pub(super) fn line_col(source: &str, offset: usize) -> (usize, usize) {
    let offset = offset.min(source.len());
    let prefix = source.get(..offset).unwrap_or(source);
    let line = 1 + prefix.bytes().filter(|byte| *byte == b'\n').count();
    let line_start = prefix.rfind('\n').map(|index| index + 1).unwrap_or(0);
    let column = prefix[line_start..].chars().count() + 1;
    (line, column)
}

/// Find a byte substring starting at `from`.
pub(super) fn find_substring(text: &str, from: usize, needle: &str) -> Option<usize> {
    let rest = text.get(from..)?;
    rest.find(needle).map(|index| from + index)
}

/// Find a byte pattern inside a byte slice starting at `from`.
pub(super) fn find_bytes(haystack: &[u8], from: usize, needle: &[u8]) -> Option<usize> {
    let rest = haystack.get(from..)?;
    rest.windows(needle.len())
        .position(|window| window == needle)
        .map(|index| from + index)
}

/// Compare a prefix case-insensitively against lowercase ASCII `needle`.
pub(super) fn starts_with_ignore_ascii_case(haystack: &[u8], start: usize, needle: &str) -> bool {
    let Some(slice) = haystack.get(start..start + needle.len()) else {
        return false;
    };
    slice.eq_ignore_ascii_case(needle.as_bytes())
}

/// CSS/JS ASCII whitespace byte.
pub(super) fn is_ws(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c)
}

/// Skip ASCII whitespace bytes.
pub(super) fn skip_ws(bytes: &[u8], mut index: usize) -> usize {
    while bytes.get(index).is_some_and(|byte| is_ws(*byte)) {
        index += 1;
    }
    index
}

/// JS regex `\w` byte.
pub(super) fn is_word_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

/// Index of the first non-whitespace byte, or the end of the text.
pub(super) fn first_non_ws(text: &str) -> usize {
    let bytes = text.as_bytes();
    let mut index = 0;

    while bytes.get(index).is_some_and(|byte| is_ws(*byte)) {
        index += 1;
    }

    index
}
