//! MDX body scanning: markdown chunks, JSX elements, and expressions.

use oxc_allocator::Allocator;
use oxc_ast::ast::{Expression, Statement};
use oxc_parser::Parser;
use oxc_span::SourceType;

use crate::runtime::markdown::markdown_to_html_with_map;

use super::context::LowerCtx;
use super::expr::{lower_expression, unwrap_expression};
use super::jsx::{lower_element, lower_fragment};
use super::map::MdxSourceMap;
use super::mapping::{is_void_tag, rewrite_mapped_tags};

/// A placeholder-backed construct lowered from JSX or an expression.
pub(crate) struct Construct {
    pub(crate) html: String,
    pub(crate) src_start: usize,
}

/// Scanned body with its markdown buffer and lowered constructs.
pub(crate) struct Scanned {
    pub(crate) markdown: String,
    pub(crate) buffer_map: MdxSourceMap,
    pub(crate) constructs: Vec<Construct>,
}

/// Placeholder comment inserted into the markdown buffer for construct `index`.
pub(crate) fn placeholder_tag(index: usize) -> String {
    format!("<!--insular-mdx-{index}-->")
}

struct Buffer {
    text: String,
    map: MdxSourceMap,
    constructs: Vec<Construct>,
}

impl Buffer {
    fn new() -> Self {
        Self {
            text: String::new(),
            map: MdxSourceMap::new(),
            constructs: Vec::new(),
        }
    }

    fn copy(&mut self, chunk: &str, src_start: usize) {
        if chunk.is_empty() {
            return;
        }
        let out_start = self.text.len();
        self.text.push_str(chunk);
        self.map.push(
            out_start,
            self.text.len(),
            src_start,
            src_start + chunk.len(),
        );
    }

    fn push_construct(&mut self, html: String, src_start: usize) {
        let index = self.constructs.len();
        let tag = placeholder_tag(index);
        let out_start = self.text.len();
        self.text.push_str(&tag);
        self.map
            .push(out_start, self.text.len(), src_start, src_start);
        self.constructs.push(Construct { html, src_start });
    }
}

/// Scan an MDX body (with imports blanked) into a placeholder markdown buffer.
pub(crate) fn scan_body(body: &str, body_base: usize, ctx: &mut LowerCtx<'_>) -> Scanned {
    let mut buffer = Buffer::new();
    let mut index = 0;

    while index < body.len() {
        if fence_start(body, index) {
            let end = fence_end(body, index);
            buffer.copy(&body[index..end], body_base + index);
            index = end;
            continue;
        }

        let ch = body[index..].chars().next().unwrap_or('\0');

        if ch == '`' {
            let end = code_span_end(body, index);
            buffer.copy(&body[index..end], body_base + index);
            index = end;
            continue;
        }

        if ch == '\\' && starts_escape(body, index) {
            let end = next_boundary(body, index + 1);
            buffer.copy(&body[index..end], body_base + index);
            index = end;
            continue;
        }

        if ch == '<' {
            if body[index..].starts_with("<!--") {
                let end = find_substring(body, index + 4, "-->")
                    .map(|found| found + 3)
                    .unwrap_or(body.len());
                buffer.copy(&body[index..end], body_base + index);
                index = end;
                continue;
            }
            if (is_fragment_start(body, index) || looks_like_jsx_tag(body, index))
                && let Some(end) = find_jsx_end(body, index)
            {
                let html = lower_construct(&body[index..end], index, body_base, ctx);
                buffer.push_construct(html, body_base + index);
                index = end;
                continue;
            }
        }

        if ch == '{' {
            if body[index..].starts_with("{{")
                && let Some(close) = body[index + 2..].find("}}")
            {
                let end = index + 2 + close + 2;
                buffer.copy(&body[index..end], body_base + index);
                index = end;
                continue;
            }
            if let Some(end) = skip_braces(body, index) {
                let inner = &body[index + 1..end - 1];
                if is_mdx_comment(inner) {
                    index = end;
                    continue;
                }
                let expression = lower_expression_slice(inner, index + 1, body_base, ctx);
                buffer.push_construct(format!("{{{{ {expression} }}}}"), body_base + index);
                index = end;
                continue;
            }
        }

        let end = next_plain_end(body, index);
        buffer.copy(&body[index..end], body_base + index);
        index = end;
    }

    Scanned {
        markdown: buffer.text,
        buffer_map: buffer.map,
        constructs: buffer.constructs,
    }
}

fn starts_escape(body: &str, index: usize) -> bool {
    body[index + 1..]
        .chars()
        .next()
        .is_some_and(|ch| ch == '{' || ch == '<')
}

fn next_boundary(text: &str, index: usize) -> usize {
    if index >= text.len() {
        return text.len();
    }
    let ch = text[index..].chars().next().unwrap_or('\0');
    index + ch.len_utf8()
}

fn next_plain_end(body: &str, index: usize) -> usize {
    let mut end = next_boundary(body, index);

    while end < body.len() {
        let ch = body[end..].chars().next().unwrap_or('\0');

        if matches!(ch, '<' | '{' | '`' | '\\' | '\n' | '~') {
            break;
        }
        end += ch.len_utf8();
    }

    end
}

fn lower_construct(
    slice: &str,
    local_start: usize,
    body_base: usize,
    ctx: &mut LowerCtx<'_>,
) -> String {
    let wrapped = format!("const __mdx = {slice};");
    let prefix = "const __mdx = ".len();
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, &wrapped, SourceType::tsx()).parse();

    if !parsed.diagnostics.is_empty() {
        let message = parsed
            .diagnostics
            .first()
            .map_or(String::new(), |error| error.to_string());
        ctx.error_at(
            body_base + local_start,
            format!("invalid MDX JSX: {message}"),
        );
        return String::new();
    }

    let delta = body_base as isize + local_start as isize - prefix as isize;

    first_initializer(&parsed.program)
        .map(|initializer| match unwrap_expression(initializer) {
            Expression::JSXElement(element) => lower_element(element, None, ctx, delta),
            Expression::JSXFragment(fragment) => lower_fragment(fragment, ctx, delta),
            _ => {
                ctx.error_at(body_base + local_start, "invalid MDX JSX construct");
                String::new()
            }
        })
        .unwrap_or_default()
}

fn first_initializer<'a>(program: &'a oxc_ast::ast::Program<'a>) -> Option<&'a Expression<'a>> {
    let Statement::VariableDeclaration(declaration) = program.body.first()? else {
        return None;
    };
    declaration.declarations.first()?.init.as_ref()
}

fn lower_expression_slice(
    inner: &str,
    local_start: usize,
    body_base: usize,
    ctx: &mut LowerCtx<'_>,
) -> String {
    if inner.trim().is_empty() {
        return String::new();
    }

    let wrapped = format!("const __e = ({inner});");
    let prefix = "const __e = (".len();
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, &wrapped, SourceType::tsx()).parse();
    let mut output = "null".to_string();

    if !parsed.diagnostics.is_empty() {
        let message = parsed
            .diagnostics
            .first()
            .map_or(String::new(), |error| error.to_string());
        ctx.error_at(
            body_base + local_start,
            format!("invalid MDX expression: {message}"),
        );
        return output;
    }

    let delta = body_base as isize + local_start as isize - prefix as isize;

    if let Some(initializer) = first_initializer(&parsed.program) {
        output = lower_expression(initializer, ctx, delta);
    }

    output
}

fn is_mdx_comment(inner: &str) -> bool {
    let trimmed = inner.trim();
    trimmed.starts_with("/*") && trimmed.ends_with("*/")
}

fn is_fragment_start(body: &str, index: usize) -> bool {
    body[index..].starts_with("<>")
}

fn looks_like_jsx_tag(body: &str, index: usize) -> bool {
    let rest = &body[index + 1..];
    let mut name_end = 0;

    for character in rest.chars() {
        if character.is_ascii_alphanumeric() || character == '-' || character == '_' {
            name_end += character.len_utf8();
        } else {
            break;
        }
    }

    if name_end == 0 {
        return false;
    }

    let after = rest[name_end..].chars().next();

    matches!(after, Some(character) if character.is_whitespace() || character == '/' || character == '>')
}

fn find_substring(text: &str, start: usize, needle: &str) -> Option<usize> {
    if start > text.len() {
        return None;
    }
    text[start..].find(needle).map(|found| start + found)
}

fn fence_start(body: &str, index: usize) -> bool {
    if index > 0 && !body[..index].ends_with('\n') {
        return false;
    }
    let line = &body[index..line_end_offset(body, index)];
    let trimmed = line.trim_start_matches([' ', '\t']);
    let indent = line.len() - trimmed.len();

    if indent > 3 {
        return false;
    }
    trimmed.starts_with("```") || trimmed.starts_with("~~~")
}

fn fence_end(body: &str, index: usize) -> usize {
    let line_end = line_end_offset(body, index);
    let line = &body[index..line_end];
    let trimmed = line.trim_start_matches([' ', '\t']);
    let fence_char = trimmed.chars().next().unwrap_or('`');
    let run = trimmed.chars().take_while(|ch| *ch == fence_char).count();
    let mut cursor = (line_end + 1).min(body.len());

    while cursor < body.len() {
        let end = line_end_offset(body, cursor);
        let line = &body[cursor..end];
        let trimmed = line.trim_start_matches([' ', '\t']);
        let closing_run = trimmed.chars().take_while(|ch| *ch == fence_char).count();
        let rest = trimmed[closing_run.min(trimmed.len())..].trim();

        if closing_run >= run && rest.is_empty() {
            return (end + 1).min(body.len());
        }
        cursor = (end + 1).min(body.len());
    }

    body.len()
}

fn line_end_offset(body: &str, start: usize) -> usize {
    body[start..]
        .find('\n')
        .map(|offset| start + offset)
        .unwrap_or(body.len())
}

fn code_span_end(body: &str, index: usize) -> usize {
    let ticks = body[index..].chars().take_while(|ch| *ch == '`').count();
    let mut cursor = index + ticks;

    while cursor < body.len() {
        if body[cursor..].starts_with('`') {
            let run = body[cursor..].chars().take_while(|ch| *ch == '`').count();

            if run == ticks {
                return cursor + run;
            }
            cursor += run;
            continue;
        }
        cursor += next_boundary(body, cursor) - cursor;
    }

    body.len()
}

fn skip_braces(source: &str, start: usize) -> Option<usize> {
    if !source[start..].starts_with('{') {
        return None;
    }
    let mut depth = 1;
    let mut cursor = start + 1;

    while cursor < source.len() {
        let rest = &source[cursor..];

        if rest.starts_with("//") {
            cursor = rest
                .find('\n')
                .map(|offset| cursor + offset + 1)
                .unwrap_or(source.len());
            continue;
        }
        if rest.starts_with("/*") {
            cursor = find_substring(source, cursor + 2, "*/")
                .map(|found| found + 2)
                .unwrap_or(source.len());
            continue;
        }

        let ch = rest.chars().next().unwrap_or('\0');

        if ch == '"' || ch == '\'' {
            cursor = skip_string(source, cursor, ch);
            continue;
        }
        if ch == '`' {
            cursor = skip_template(source, cursor);
            continue;
        }
        if ch == '{' {
            depth += 1;
        } else if ch == '}' {
            depth -= 1;
            if depth == 0 {
                return Some(cursor + 1);
            }
        }
        cursor += ch.len_utf8();
    }

    None
}

fn skip_string(text: &str, start: usize, quote: char) -> usize {
    let mut cursor = start + quote.len_utf8();

    while cursor < text.len() {
        let ch = text[cursor..].chars().next().unwrap_or('\0');

        if ch == '\\' {
            cursor += 1;

            if cursor < text.len() {
                cursor += text[cursor..]
                    .chars()
                    .next()
                    .map(char::len_utf8)
                    .unwrap_or(0);
            }
            continue;
        }
        cursor += ch.len_utf8();
        if ch == quote {
            return cursor;
        }
    }

    text.len()
}

fn skip_template(text: &str, start: usize) -> usize {
    let mut cursor = start + 1;

    while cursor < text.len() {
        let rest = &text[cursor..];
        let ch = rest.chars().next().unwrap_or('\0');

        if ch == '\\' {
            cursor += 1;
            if cursor < text.len() {
                cursor += text[cursor..]
                    .chars()
                    .next()
                    .map(char::len_utf8)
                    .unwrap_or(0);
            }
            continue;
        }
        if ch == '`' {
            return cursor + 1;
        }
        if rest.starts_with("${") {
            if let Some(end) = skip_braces(text, cursor + 1) {
                cursor = end;
                continue;
            }
            return text.len();
        }
        cursor += ch.len_utf8();
    }

    text.len()
}

fn find_jsx_end(source: &str, start: usize) -> Option<usize> {
    if source[start..].starts_with("<>") {
        return find_fragment_end(source, start);
    }

    let opening_end = scan_opening_tag_end(source, start)?;
    if tag_is_self_closing(source, start, opening_end) {
        return Some(opening_end);
    }

    let mut cursor = opening_end;

    while cursor < source.len() {
        let rest = &source[cursor..];

        if rest.starts_with("<!--") {
            cursor = find_substring(source, cursor + 4, "-->")
                .map(|found| found + 3)
                .unwrap_or(source.len());
            continue;
        }

        let ch = rest.chars().next().unwrap_or('\0');

        if ch == '{' {
            cursor = skip_braces(source, cursor)?;
            continue;
        }
        if ch == '<' {
            if rest.starts_with("</") {
                return scan_closing_tag_end(source, cursor);
            }
            if is_fragment_start(source, cursor) || looks_like_jsx_tag(source, cursor) {
                cursor = find_jsx_end(source, cursor)?;
                continue;
            }
        }
        cursor += ch.len_utf8();
    }

    None
}

fn find_fragment_end(source: &str, start: usize) -> Option<usize> {
    let mut depth = 1usize;
    let mut cursor = start + 2;

    while cursor < source.len() {
        let rest = &source[cursor..];

        if rest.starts_with("<!--") {
            cursor = find_substring(source, cursor + 4, "-->")
                .map(|found| found + 3)
                .unwrap_or(source.len());
            continue;
        }
        if rest.starts_with("</>") {
            depth -= 1;
            cursor += 3;
            if depth == 0 {
                return Some(cursor);
            }
            continue;
        }
        if rest.starts_with("<>") {
            depth += 1;
            cursor += 2;
            continue;
        }

        let ch = rest.chars().next().unwrap_or('\0');

        if ch == '{' {
            cursor = skip_braces(source, cursor)?;
            continue;
        }
        if ch == '<' && looks_like_jsx_tag(source, cursor) {
            cursor = find_jsx_end(source, cursor)?;
            continue;
        }
        cursor += ch.len_utf8();
    }

    None
}

fn scan_opening_tag_end(source: &str, start: usize) -> Option<usize> {
    let mut cursor = start + 1;

    while cursor < source.len() {
        let rest = &source[cursor..];
        let ch = rest.chars().next().unwrap_or('\0');

        if ch == '{' {
            cursor = skip_braces(source, cursor)?;
            continue;
        }
        if ch == '"' || ch == '\'' {
            cursor = skip_string(source, cursor, ch);
            continue;
        }
        if ch == '<' && (is_fragment_start(source, cursor) || looks_like_jsx_tag(source, cursor)) {
            cursor = find_jsx_end(source, cursor)?;
            continue;
        }
        if ch == '>' {
            return Some(cursor + 1);
        }
        cursor += ch.len_utf8();
    }

    None
}

fn scan_closing_tag_end(source: &str, start: usize) -> Option<usize> {
    find_substring(source, start + 2, ">").map(|found| found + 1)
}

fn tag_is_self_closing(source: &str, start: usize, opening_end: usize) -> bool {
    let token = &source[start..opening_end];
    let before = token[..token.len() - 1].trim_end();

    if before.ends_with('/') {
        return true;
    }

    let name_start = 1;
    let name_len = token[name_start..]
        .chars()
        .take_while(|ch| ch.is_ascii_alphanumeric() || *ch == '-' || *ch == '_')
        .map(char::len_utf8)
        .sum::<usize>();

    is_void_tag(&token[name_start..name_start + name_len].to_ascii_lowercase())
}

/// Assemble lowered markdown HTML, placeholder substitutions, and a source map.
pub(crate) fn assemble_body(
    scanned: &Scanned,
    source: &str,
    mapping: &std::collections::BTreeMap<String, String>,
) -> (String, MdxSourceMap) {
    let (raw_html, md_map) = markdown_to_html_with_map(&scanned.markdown);
    let (mapped_html, html_map) = rewrite_mapped_tags(&raw_html, mapping);
    let identity_html_map = html_map.is_empty();
    let mut output = String::with_capacity(mapped_html.len());
    let mut map = MdxSourceMap::new();
    let mut cursor = 0;

    let map_offset = |offset: usize| -> usize {
        let raw_offset = if identity_html_map {
            offset
        } else {
            html_map.map_offset(&mapped_html, &raw_html, offset)
        };
        let buffer_offset = md_map
            .map_offset(&raw_html, &scanned.markdown, raw_offset)
            .unwrap_or(scanned.markdown.len());
        scanned
            .buffer_map
            .map_offset(&scanned.markdown, source, buffer_offset)
    };

    for (index, construct) in scanned.constructs.iter().enumerate() {
        let tag = placeholder_tag(index);
        let position = mapped_html[cursor..]
            .find(&tag)
            .map(|found| cursor + found)
            .unwrap_or(mapped_html.len());
        emit_markdown_span(
            &mut output,
            &mut map,
            &mapped_html,
            cursor,
            position,
            &map_offset,
        );
        let out_start = output.len();
        output.push_str(&construct.html);
        map.push(
            out_start,
            output.len(),
            construct.src_start,
            construct.src_start,
        );
        cursor = (position + tag.len()).min(mapped_html.len());
    }

    emit_markdown_span(
        &mut output,
        &mut map,
        &mapped_html,
        cursor,
        mapped_html.len(),
        &map_offset,
    );

    (output, map)
}

fn emit_markdown_span(
    output: &mut String,
    map: &mut MdxSourceMap,
    html: &str,
    start: usize,
    end: usize,
    map_offset: &impl Fn(usize) -> usize,
) {
    if end <= start {
        return;
    }
    let text = &html[start..end];
    let src_start = map_offset(start);
    let src_end = map_offset(end).max(src_start);
    let out_start = output.len();
    output.push_str(text);
    map.push(out_start, output.len(), src_start, src_end);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brace_and_string_scanners_handle_adversarial_input() {
        assert_eq!(skip_braces("}", 0), None);
        assert_eq!(skip_braces("{}", 0), Some(2));
        assert_eq!(skip_braces("{'}'}", 0), Some(5));
        assert_eq!(skip_braces("{\"a\\\"b\"}", 0), Some(8));
        assert_eq!(skip_braces("{`a${b}`}", 0), Some(9));
        assert_eq!(skip_braces("{`${`nested`}`}", 0), Some(15));
        assert_eq!(skip_braces("{/* } */ 1}", 0), Some(11));
        assert_eq!(skip_braces("{// }\n}", 0), Some(7));
        assert_eq!(skip_braces("{`unterminated", 0), None);
        assert_eq!(skip_braces("{`${", 0), None);
        assert_eq!(skip_braces("{`\\", 0), None);
        assert_eq!(skip_braces("{\\\n}", 0), Some(4));
        assert_eq!(skip_braces("{", 0), None);
        assert_eq!(skip_braces("{}", 1), None);
        assert_eq!(skip_string("'a'", 0, '\''), 3);
        assert_eq!(skip_string("'a", 0, '\''), 2);
    }

    #[test]
    fn fence_and_code_span_scanners_handle_edges() {
        assert!(fence_start("```x\n", 0));
        assert!(!fence_start("x```", 0));
        assert!(!fence_start("    ```\n", 0));
        assert_eq!(fence_end("```\ncode\n```\nrest", 0), 13);
        assert_eq!(fence_end("```\ncode", 0), 8);
        assert_eq!(fence_end("~~~\na\n~~~\nrest", 0), 10);
        assert_eq!(code_span_end("`a` rest", 0), 3);
        assert_eq!(code_span_end("``a`b`` rest", 0), 7);
        assert_eq!(code_span_end("`unterminated", 0), 13);
    }

    #[test]
    fn scanner_helpers_handle_direct_edges() {
        let mut buffer = Buffer::new();
        buffer.copy("", 0);
        assert!(buffer.text.is_empty());
        assert_eq!(next_boundary("a", 1), 1);
        assert_eq!(find_substring("a", 2, "x"), None);
        assert_eq!(skip_template("`\\a`", 0), 4);
        assert_eq!(find_jsx_end("<A>x", 0), None);
        assert_eq!(find_fragment_end("<>text", 0), None);
        assert_eq!(find_fragment_end("<><!-- x --></>", 0), Some(15));

        let imports = crate::site::mdx::imports::ImportTable::default();
        let mapping = std::collections::BTreeMap::new();
        let defaults = std::collections::BTreeMap::new();
        let mut ctx = LowerCtx::new(
            std::path::Path::new("x.mdx"),
            "x",
            &imports,
            &mapping,
            &defaults,
        );
        assert!(lower_construct("x", 0, 0, &mut ctx).is_empty());
        assert!(
            ctx.diagnostics[0]
                .message
                .contains("invalid MDX JSX construct")
        );
        assert_eq!(lower_expression_slice("", 0, 0, &mut ctx), "");
        let allocator = Allocator::default();
        let parsed = Parser::new(&allocator, "1 + 2;", SourceType::tsx()).parse();
        assert!(first_initializer(&parsed.program).is_none());
    }

    #[test]
    fn jsx_scanners_find_ends_and_reject_bad_shapes() {
        assert_eq!(find_jsx_end("<A />", 0), Some(5));
        assert_eq!(find_jsx_end("<A><B /></A>", 0), Some(12));
        assert_eq!(find_jsx_end("<><A /></>", 0), Some(10));
        assert_eq!(find_jsx_end("<A>{'}'}</A>", 0), Some(12));
        assert_eq!(find_jsx_end("<A><!-- x --></A>", 0), Some(17));
        assert_eq!(find_jsx_end("<A>{", 0), None);
        assert_eq!(find_jsx_end("<br>", 0), Some(4));
        assert_eq!(find_jsx_end("<A", 0), None);
        assert_eq!(find_jsx_end("<A></B", 0), None);
        assert_eq!(find_jsx_end("x", 0), None);
        assert_eq!(find_fragment_end("<>{", 0), None);
        assert!(!looks_like_jsx_tag("<3", 0));
        assert!(!looks_like_jsx_tag("<https://x>", 0));
        assert!(looks_like_jsx_tag("<A>", 0));
        assert!(looks_like_jsx_tag("<a-b x>", 0));
        assert!(is_mdx_comment(" /* x */ "));
        assert!(!is_mdx_comment(" /* x */ y"));
    }
}
