//! Frontmatter component mapping and HTML tag rewriting.

use std::collections::{BTreeMap, BTreeSet};

use insular_core::template::analyze::STANDARD_HTML_ELEMENTS;
use insular_core::{Diagnostic, Value};

use super::map::MdxSourceMap;

const VOID_TAGS: &[&str] = &[
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "param", "source",
    "track", "wbr",
];

/// Parse the frontmatter `components` map from `name` to target tag.
///
/// Mapping keys are normalized to lowercase; values must be lowercase tag
/// names. For MDX documents, component targets must be imported in the file.
pub(crate) fn parse_component_mapping(
    frontmatter: &BTreeMap<String, Value>,
    imported_tags: &BTreeSet<String>,
    require_import: bool,
    path: &std::path::Path,
    diagnostics: &mut Vec<Diagnostic>,
) -> BTreeMap<String, String> {
    let Some(value) = frontmatter.get("components") else {
        return BTreeMap::new();
    };

    let Value::Map(entries) = value else {
        diagnostics.push(Diagnostic::new(
            path,
            1,
            1,
            "frontmatter `components` must be a map of tag names",
        ));
        return BTreeMap::new();
    };

    let mut mapping = BTreeMap::new();

    for (key, value) in entries {
        let key_name = key.to_ascii_lowercase();
        let Value::Str(target) = value else {
            diagnostics.push(Diagnostic::new(
                path,
                1,
                1,
                format!("component mapping `{key}` must be a tag name string"),
            ));
            continue;
        };
        let target = target.to_string();

        if !is_valid_tag(&target) {
            diagnostics.push(Diagnostic::new(
                path,
                1,
                1,
                format!("component mapping `{key}` has invalid target `{target}`"),
            ));
            continue;
        }
        if !is_valid_tag(&key_name) {
            diagnostics.push(Diagnostic::new(
                path,
                1,
                1,
                format!("component mapping key `{key}` is not a tag name"),
            ));
            continue;
        }

        let is_standard = STANDARD_HTML_ELEMENTS.contains(&target.as_str());
        let is_imported = imported_tags.contains(&target);

        if require_import && !is_standard && !is_imported {
            diagnostics.push(Diagnostic::new(
                path,
                1,
                1,
                format!(
                    "component mapping target `{target}` for `{key}` is not imported or a standard HTML element"
                ),
            ));
            continue;
        }

        mapping.insert(key_name, target);
    }

    mapping
}

fn is_valid_tag(name: &str) -> bool {
    !name.is_empty()
        && !name.starts_with('-')
        && !name.ends_with('-')
        && name.chars().all(|character| {
            character.is_ascii_lowercase() || character.is_ascii_digit() || character == '-'
        })
}

/// Whether `tag` is a standard HTML void element.
pub(crate) fn is_void_tag(tag: &str) -> bool {
    VOID_TAGS.contains(&tag)
}

/// Rewrite open and close tags whose lowercase name appears in `mapping`.
///
/// The returned map relates offsets in the rewritten HTML to the input HTML;
/// an empty mapping returns the input unchanged with an empty map.
pub(crate) fn rewrite_mapped_tags(
    html: &str,
    mapping: &BTreeMap<String, String>,
) -> (String, MdxSourceMap) {
    if mapping.is_empty() {
        return (html.to_string(), MdxSourceMap::new());
    }

    let mut output = String::with_capacity(html.len());
    let mut map = MdxSourceMap::new();
    let mut index = 0;

    while index < html.len() {
        let Some(open) = html[index..].find('<').map(|found| index + found) else {
            push_copy(&mut output, &mut map, &html[index..], index);
            break;
        };

        if open > index {
            push_copy(&mut output, &mut map, &html[index..open], index);
        }

        let Some(close) = tag_end(html, open) else {
            push_copy(&mut output, &mut map, &html[open..], open);
            break;
        };

        let token = &html[open..close];
        let out_start = output.len();

        match rewrite_token(token, mapping) {
            Some(replacement) => output.push_str(&replacement),
            None => output.push_str(token),
        }

        map.push(out_start, output.len(), open, open);
        index = close;
    }

    (output, map)
}

fn push_copy(output: &mut String, map: &mut MdxSourceMap, text: &str, source_start: usize) {
    let out_start = output.len();
    output.push_str(text);
    map.push(
        out_start,
        output.len(),
        source_start,
        source_start + text.len(),
    );
}

fn tag_end(html: &str, open: usize) -> Option<usize> {
    if html[open..].starts_with("<!--") {
        return html[open..]
            .find("-->")
            .map(|end| open + end + 3)
            .or(Some(html.len()));
    }
    if html[open..].starts_with("<![CDATA[") {
        return html[open..]
            .find("]]>")
            .map(|end| open + end + 3)
            .or(Some(html.len()));
    }

    let bytes = html.as_bytes();
    let mut index = open + 1;
    let mut quote: Option<u8> = None;

    while index < bytes.len() {
        let byte = bytes[index];

        match quote {
            Some(mark) => {
                if byte == mark {
                    quote = None;
                }
            }
            None if byte == b'"' || byte == b'\'' => quote = Some(byte),
            None if byte == b'>' => return Some(index + 1),
            None => {}
        }
        index += 1;
    }

    None
}

fn rewrite_token(token: &str, mapping: &BTreeMap<String, String>) -> Option<String> {
    if token.starts_with("<!--") || token.starts_with("<!") || token.starts_with("<?") {
        return None;
    }

    if let Some(rest) = token.strip_prefix("</") {
        let name = tag_name(rest)?;
        let target = lookup(mapping, &name)?;
        return Some(format!("</{target}>"));
    }

    let rest = token.strip_prefix('<')?;
    let raw_name = tag_name(rest)?;
    let target = lookup(mapping, &raw_name)?;
    let self_closing = token.ends_with("/>");
    let body_end = token.len().saturating_sub(if self_closing { 2 } else { 1 });
    let attributes = &token[1 + raw_name.len()..body_end];

    let mut replacement = format!("<{target}{attributes}>");

    if self_closing || is_void_tag(&raw_name) {
        replacement.push_str(&format!("</{target}>"));
    }

    Some(replacement)
}

fn lookup(mapping: &BTreeMap<String, String>, name: &str) -> Option<String> {
    mapping.get(&name.to_ascii_lowercase()).cloned()
}

fn tag_name(text: &str) -> Option<String> {
    let mut end = 0;

    for character in text.chars() {
        if character.is_ascii_alphanumeric()
            || character == '-'
            || character == ':'
            || character == '_'
        {
            end += character.len_utf8();
        } else {
            break;
        }
    }

    if end == 0 {
        return None;
    }

    Some(text[..end].to_string())
}

pub(crate) fn escape_attribute(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('{', "&#123;")
        .replace('}', "&#125;")
}

pub(crate) fn escape_text(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('{', "&#123;")
        .replace('}', "&#125;")
}

pub(crate) fn single_quoted(value: &str) -> String {
    let mut out = String::from("'");

    for character in value.chars() {
        match character {
            '\'' => out.push_str("\\'"),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            other => out.push(other),
        }
    }
    out.push('\'');
    out
}
