//! Analysis of `.svg` component files: declaration header handling and
//! single `<svg>` root validation.

use std::path::Path;

use crate::Diagnostic;
use crate::error::TemplateError;
use crate::template::ast::Template;

use super::Aliases;
use super::analyzer::Analyzer;
use super::import::ImportStack;

/// Whether a path names an `.svg` component file.
pub(super) fn is_svg_path(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .is_some_and(|ext| ext.eq_ignore_ascii_case("svg"))
}

/// Analyze an `.svg` component body with the regular template analyzer.
///
/// Leading XML prologs, DOCTYPE declarations, and comment headers are
/// accepted; the file must contain exactly one root element and that root
/// must be `<svg>`. Only the root element is kept in the analyzed template so
/// the component renders inline as the `<svg>` root.
pub(super) fn analyze_svg_with_stack(
    source: &str,
    origin: &Path,
    stack: &mut ImportStack,
    aliases: &Aliases,
    tag: &str,
) -> Result<Template, TemplateError> {
    let prepared = prepare_svg_source(source);
    let source_map = mrk_parse_html::SourceMap::new(&prepared);
    let document = mrk_parse_html::parse_document(&prepared).map_err(|err| {
        let span = err.span();
        let message = format!(
            "SVG component `{tag}` (`{}`) parse error: {err}",
            origin.display()
        );
        svg_error(origin, &source_map, span.start(), message)
    })?;

    let root = validate_svg_root(&document.nodes, origin, &source_map, tag)?.clone();

    let mut analyzer = Analyzer::new(&prepared, origin, stack, aliases);
    analyzer.analyze_document(std::slice::from_ref(&mrk_parse_html::Node::Element(root)))?;

    if analyzer.diagnostics.is_empty() {
        Ok(analyzer.finish())
    } else {
        Err(TemplateError {
            diagnostics: analyzer.diagnostics,
        })
    }
}

/// Blank a leading UTF-8 BOM and leading XML/DOCTYPE declarations with
/// whitespace of the same byte length, preserving line breaks so source
/// positions still point into the original file. Comments are left for the
/// parser and dropped with the other non-root top-level nodes.
fn prepare_svg_source(source: &str) -> String {
    let mut bytes = source.as_bytes().to_vec();
    let mut index = blank_bom(&mut bytes);

    loop {
        let start = index;
        index = skip_ascii_whitespace(&bytes, index);

        if starts_with(&bytes, index, b"<!--") {
            let Some(end) = find_bytes(&bytes, index + 4, b"-->") else {
                break;
            };
            index = end + 3;
            continue;
        }

        if starts_with(&bytes, index, b"<?") || starts_with(&bytes, index, b"<!") {
            let Some(end) = find_byte(&bytes, index, b'>') else {
                break;
            };
            blank_range(&mut bytes, start, end + 1);
            index = end + 1;
            continue;
        }

        break;
    }

    String::from_utf8_lossy(&bytes).into_owned()
}

fn blank_bom(bytes: &mut [u8]) -> usize {
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        bytes[..3].copy_from_slice("\u{2003}".as_bytes());
        return 3;
    }

    0
}

fn skip_ascii_whitespace(bytes: &[u8], mut index: usize) -> usize {
    while bytes.get(index).is_some_and(u8::is_ascii_whitespace) {
        index += 1;
    }

    index
}

fn starts_with(bytes: &[u8], index: usize, needle: &[u8]) -> bool {
    bytes
        .get(index..index + needle.len())
        .is_some_and(|candidate| candidate == needle)
}

fn find_byte(bytes: &[u8], from: usize, needle: u8) -> Option<usize> {
    bytes
        .get(from..)?
        .iter()
        .position(|&byte| byte == needle)
        .map(|offset| from + offset)
}

fn find_bytes(bytes: &[u8], from: usize, needle: &[u8]) -> Option<usize> {
    bytes
        .get(from..)?
        .windows(needle.len())
        .position(|window| window == needle)
        .map(|offset| from + offset)
}

fn blank_range(bytes: &mut [u8], start: usize, end: usize) {
    for byte in &mut bytes[start..end] {
        if *byte != b'\n' && *byte != b'\r' {
            *byte = b' ';
        }
    }
}

fn validate_svg_root<'a>(
    nodes: &'a [mrk_parse_html::Node],
    origin: &Path,
    source_map: &mrk_parse_html::SourceMap<'_>,
    tag: &str,
) -> Result<&'a mrk_parse_html::Element, TemplateError> {
    let elements: Vec<&mrk_parse_html::Element> = nodes
        .iter()
        .filter_map(|node| match node {
            mrk_parse_html::Node::Element(element) => Some(element),
            _ => None,
        })
        .collect();
    let has_extra_text = nodes.iter().any(has_non_whitespace_text);

    if has_extra_text || elements.len() != 1 {
        let offset = elements.get(1).map_or(0, |element| element.span.start());
        let message = format!(
            "SVG component `{tag}` (`{}`) must have exactly one root element",
            origin.display()
        );
        return Err(svg_error(origin, source_map, offset, message));
    }

    let root = elements[0];

    if root.name != "svg" {
        let message = format!(
            "SVG component `{tag}` (`{}`) must have an `<svg>` root element, found `<{}>`",
            origin.display(),
            root.local_name
        );
        return Err(svg_error(
            origin,
            source_map,
            root.name_span.start(),
            message,
        ));
    }

    Ok(root)
}

fn has_non_whitespace_text(node: &mrk_parse_html::Node) -> bool {
    matches!(node, mrk_parse_html::Node::Text(text) if !text.value.trim().is_empty())
}

fn svg_error(
    origin: &Path,
    source_map: &mrk_parse_html::SourceMap<'_>,
    offset: usize,
    message: String,
) -> TemplateError {
    let position = source_map.line_column(offset);
    TemplateError::new(Diagnostic::new(
        origin,
        position.line,
        position.column,
        message,
    ))
}
