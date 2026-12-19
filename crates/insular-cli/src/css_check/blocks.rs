//! At-rule block range scanning for `@page` declarations.

use super::source::{find_bytes, find_substring, is_word_byte, starts_with_ignore_ascii_case};

/// A contiguous byte range inside a block.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct BlockRange {
    pub(super) start: usize,
    pub(super) end: usize,
}

pub(super) fn find_at_rule_block_ranges(text: &str, at_rule: &str) -> Vec<BlockRange> {
    let bytes = text.as_bytes();
    let mut ranges = Vec::new();
    let mut search = 0;

    while let Some(start) = find_at_rule_start(text, search, at_rule) {
        let after = start + 1 + at_rule.len();
        let Some(open) = find_substring(text, after, "{") else {
            break;
        };

        match find_matching_brace(bytes, open) {
            Some(close) => {
                ranges.push(BlockRange {
                    start: open + 1,
                    end: close,
                });
                search = close + 1;
            }
            None => {
                ranges.push(BlockRange {
                    start: open + 1,
                    end: bytes.len(),
                });
                break;
            }
        }
    }

    ranges
}

fn find_at_rule_start(text: &str, from: usize, at_rule: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut search = from;

    while let Some(at) = find_bytes(bytes, search, b"@") {
        let name_start = at + 1;

        if starts_with_ignore_ascii_case(bytes, name_start, at_rule) {
            let after = name_start + at_rule.len();
            let boundary = !bytes.get(after).is_some_and(|byte| is_word_byte(*byte));

            if boundary {
                return Some(at);
            }
        }

        search = at + 1;
    }

    None
}

fn find_matching_brace(bytes: &[u8], open: usize) -> Option<usize> {
    let mut depth = 0usize;

    for (index, byte) in bytes.iter().enumerate().skip(open) {
        match byte {
            b'{' => depth += 1,
            b'}' => {
                depth = depth.saturating_sub(1);

                if depth == 0 {
                    return Some(index);
                }
            }
            _ => {}
        }
    }

    None
}

pub(super) fn is_inside_ranges(index: usize, ranges: &[BlockRange]) -> bool {
    ranges
        .iter()
        .any(|range| index >= range.start && index < range.end)
}
