//! Byte-offset mapping between rendered markdown HTML and its source.

/// A slice of rendered HTML that came from a markdown source range.
#[derive(Debug, Clone)]
pub(crate) struct SourceSegment {
    pub(crate) out_start: usize,
    pub(crate) out_end: usize,
    pub(crate) md_start: usize,
    pub(crate) md_end: usize,
}

/// Maps byte offsets in rendered markdown HTML back to markdown source.
#[derive(Debug, Clone, Default)]
pub(crate) struct MarkdownSourceMap {
    segments: Vec<SourceSegment>,
}

impl MarkdownSourceMap {
    pub(crate) fn from_segments(segments: Vec<SourceSegment>) -> Self {
        Self { segments }
    }

    /// Map an HTML byte offset to a byte offset in the markdown source.
    pub(crate) fn map_offset(
        &self,
        html: &str,
        markdown: &str,
        html_offset: usize,
    ) -> Option<usize> {
        let segment = self
            .segments
            .iter()
            .find(|segment| html_offset < segment.out_end)
            .or_else(|| self.segments.last())?;
        Some(map_within_segment(html, markdown, segment, html_offset))
    }

    /// Map an HTML byte offset to a one-based `(line, column)` in markdown.
    pub(crate) fn map_position(
        &self,
        html: &str,
        markdown: &str,
        html_offset: usize,
    ) -> (usize, usize) {
        let markdown_offset = self.map_offset(html, markdown, html_offset).unwrap_or(0);
        line_column_at(markdown, markdown_offset)
    }
}

fn map_within_segment(
    html: &str,
    markdown: &str,
    segment: &SourceSegment,
    html_offset: usize,
) -> usize {
    let out_len = segment.out_end.saturating_sub(segment.out_start);
    let md_len = segment.md_end.saturating_sub(segment.md_start);
    let relative = html_offset.saturating_sub(segment.out_start).min(out_len);
    let out_slice = &html[segment.out_start..segment.out_end];
    let md_slice = &markdown[segment.md_start..segment.md_end];

    if out_slice == md_slice {
        return segment.md_start + relative.min(md_len);
    }

    let out_prefix = &out_slice[..relative];
    let newlines = out_prefix.matches('\n').count();
    let column = out_prefix
        .rsplit('\n')
        .next()
        .map(|line| line.chars().count())
        .unwrap_or(0);
    let md_line_start = markdown_line_start(md_slice, newlines);
    let md_line_end = md_slice[md_line_start..]
        .find('\n')
        .map(|index| md_line_start + index)
        .unwrap_or(md_len);
    let md_line = &md_slice[md_line_start..md_line_end];
    let byte_in_line = md_line
        .char_indices()
        .nth(column)
        .map(|(index, _)| index)
        .unwrap_or(md_line.len());

    (segment.md_start + md_line_start + byte_in_line).min(segment.md_end)
}

fn markdown_line_start(md_slice: &str, newlines: usize) -> usize {
    if newlines == 0 {
        return 0;
    }

    md_slice
        .match_indices('\n')
        .nth(newlines - 1)
        .map(|(index, _)| index + 1)
        .unwrap_or(md_slice.len())
}

/// Convert a byte offset in `source` to a one-based `(line, column)`.
pub(crate) fn line_column_at(source: &str, offset: usize) -> (usize, usize) {
    let mut clamped = offset.min(source.len());

    while clamped > 0 && !source.is_char_boundary(clamped) {
        clamped -= 1;
    }

    let mut line = 1;
    let mut line_start = 0;

    for (index, ch) in source.char_indices() {
        if index >= clamped {
            break;
        }

        if ch == '\n' {
            line += 1;
            line_start = index + 1;
        }
    }

    let column = source[line_start..clamped].chars().count() + 1;
    (line, column)
}

/// Convert a one-based `(line, column)` in `source` to a byte offset.
pub(crate) fn line_column_to_offset(source: &str, line: usize, column: usize) -> usize {
    let mut current_line = 1;
    let mut line_start = 0;

    for (index, ch) in source.char_indices() {
        if current_line == line {
            break;
        }

        if ch == '\n' {
            current_line += 1;
            line_start = index + 1;
        }
    }

    if current_line < line {
        return source.len();
    }

    let mut offset = line_start;
    let target = column.saturating_sub(1);

    for (seen, (index, ch)) in source[line_start..].char_indices().enumerate() {
        if ch == '\n' {
            break;
        }

        if seen == target {
            return (line_start + index).min(source.len());
        }

        offset = line_start + index + ch.len_utf8();
    }

    offset.min(source.len())
}
