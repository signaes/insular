//! Source mapping from lowered MDX template output back to MDX source.

use crate::runtime::markdown::{line_column_at, line_column_to_offset};

/// A contiguous output range mapped onto a source range.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MapPiece {
    pub(crate) out_start: usize,
    pub(crate) out_end: usize,
    pub(crate) src_start: usize,
    pub(crate) src_end: usize,
}

/// Ordered output-to-source byte ranges for lowered MDX output.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct MdxSourceMap {
    pieces: Vec<MapPiece>,
}

impl MdxSourceMap {
    /// Start an empty source map.
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// Whether no output range has been recorded.
    pub(crate) fn is_empty(&self) -> bool {
        self.pieces.is_empty()
    }

    /// Record an output range mapped onto a source range.
    pub(crate) fn push(
        &mut self,
        out_start: usize,
        out_end: usize,
        src_start: usize,
        src_end: usize,
    ) {
        if out_end > out_start {
            self.pieces.push(MapPiece {
                out_start,
                out_end,
                src_start,
                src_end,
            });
        }
    }

    /// Map a byte offset in `output` to a byte offset in `source`.
    pub(crate) fn map_offset(&self, output: &str, source: &str, offset: usize) -> usize {
        let Some(piece) = self
            .pieces
            .iter()
            .find(|piece| offset < piece.out_end)
            .or_else(|| self.pieces.last())
        else {
            return 0;
        };
        map_within_piece(output, source, piece, offset)
    }

    /// Append another map's pieces shifted by `shift` output bytes.
    pub(crate) fn append_offset(&mut self, other: &Self, shift: usize) {
        for piece in &other.pieces {
            self.push(
                piece.out_start + shift,
                piece.out_end + shift,
                piece.src_start,
                piece.src_end,
            );
        }
    }

    /// Map a one-based line and column in `output` to `source`.
    pub(crate) fn map_position(
        &self,
        output: &str,
        source: &str,
        line: usize,
        column: usize,
    ) -> (usize, usize) {
        let offset = line_column_to_offset(output, line, column);
        let mapped = self.map_offset(output, source, offset);
        line_column_at(source, mapped)
    }
}

fn map_within_piece(output: &str, source: &str, piece: &MapPiece, offset: usize) -> usize {
    let out_len = piece.out_end.saturating_sub(piece.out_start);
    let src_len = piece.src_end.saturating_sub(piece.src_start);

    if src_len == 0 {
        return piece.src_start.min(source.len());
    }

    let relative = offset.saturating_sub(piece.out_start).min(out_len);
    let relative = clamp_char_boundary(&output[piece.out_start..piece.out_end], relative);
    let out_slice = &output[piece.out_start..piece.out_end];
    let src_slice = &source[piece.src_start..piece.src_end];

    if out_slice == src_slice {
        return piece.src_start + clamp_char_boundary(src_slice, relative);
    }

    let out_prefix = &out_slice[..relative];
    let newlines = out_prefix.matches('\n').count();
    let column = out_prefix
        .rsplit('\n')
        .next()
        .map(|line| line.chars().count())
        .unwrap_or(0);
    let src_line_start = source_line_start(src_slice, newlines);
    let src_line_end = src_slice[src_line_start..]
        .find('\n')
        .map(|index| src_line_start + index)
        .unwrap_or(src_len);
    let src_line = &src_slice[src_line_start..src_line_end];
    let byte_in_line = src_line
        .char_indices()
        .nth(column)
        .map(|(index, _)| index)
        .unwrap_or(src_line.len());

    (piece.src_start + src_line_start + byte_in_line).min(piece.src_end)
}

fn clamp_char_boundary(text: &str, offset: usize) -> usize {
    let mut clamped = offset.min(text.len());

    while clamped > 0 && !text.is_char_boundary(clamped) {
        clamped -= 1;
    }
    clamped
}

fn source_line_start(text: &str, newlines: usize) -> usize {
    if newlines == 0 {
        return 0;
    }

    text.match_indices('\n')
        .nth(newlines - 1)
        .map(|(index, _)| index + 1)
        .unwrap_or(text.len())
}
