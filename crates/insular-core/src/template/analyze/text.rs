//! Text and attribute interpolation parsing.

use crate::expr::parse as parse_expr;
use crate::template::ast::{AttrChunk, TextChunk};

pub(super) fn parse_text(text: &str) -> Vec<TextChunk> {
    let mut chunks = Vec::new();
    let mut current = String::new();
    let mut chars = text.chars().peekable();

    while let Some(ch) = chars.next() {
        if !starts_interpolation(ch, &mut chars) {
            current.push(ch);
            continue;
        }

        chars.next();
        flush_text(&mut chunks, &mut current);
        let (expr, closed) = read_braced_expr(&mut chars);
        push_parsed_chunk(&mut chunks, expr, closed);
    }

    flush_text(&mut chunks, &mut current);
    chunks
}

fn flush_text(chunks: &mut Vec<TextChunk>, current: &mut String) {
    if current.is_empty() {
        return;
    }

    chunks.push(TextChunk::Static(std::mem::take(current)));
}

fn read_braced_expr(chars: &mut std::iter::Peekable<std::str::Chars<'_>>) -> (String, bool) {
    let mut expr = String::new();
    let mut depth = 0;
    let mut closed = false;
    let mut quote: Option<char> = None;
    let mut escaped = false;

    while let Some(ch) = chars.next() {
        if let Some(active) = quote {
            expr.push(ch);
            let (next_quote, next_escaped) = match (escaped, ch == active, ch == '\\') {
                (true, _, _) => (Some(active), false),
                (false, true, _) => (None, false),
                (false, false, true) => (Some(active), true),
                _ => (Some(active), false),
            };
            quote = next_quote;
            escaped = next_escaped;
            continue;
        }

        match ch {
            '\'' | '"' => {
                quote = Some(ch);
                expr.push(ch);
            }
            '{' => {
                depth += 1;
                expr.push(ch);
            }
            '}' => {
                if closes_interpolation(depth, chars) {
                    chars.next();
                    closed = true;
                    break;
                }

                if depth > 0 {
                    depth -= 1;
                    expr.push(ch);
                }
            }
            _ => expr.push(ch),
        }
    }

    (expr, closed)
}

fn push_parsed_chunk(chunks: &mut Vec<TextChunk>, expr: String, closed: bool) {
    if !closed {
        chunks.push(TextChunk::Static(format!("{{{{{expr}}}")));
        return;
    }

    match parse_expr(&expr) {
        Ok(parsed) => chunks.push(TextChunk::Expr(parsed)),
        Err(_) => chunks.push(TextChunk::Static(format!("{{{{{expr}}}}}"))),
    }
}

pub(super) fn parse_attr_value(value: &str) -> Vec<AttrChunk> {
    parse_text(value)
        .into_iter()
        .map(|chunk| match chunk {
            TextChunk::Static(s) => AttrChunk::Static(s),
            TextChunk::Expr(e) => AttrChunk::Expr(e),
        })
        .collect()
}

fn starts_interpolation(ch: char, chars: &mut std::iter::Peekable<std::str::Chars<'_>>) -> bool {
    ch == '{' && chars.peek() == Some(&'{')
}

fn closes_interpolation(
    depth: usize,
    chars: &mut std::iter::Peekable<std::str::Chars<'_>>,
) -> bool {
    depth == 0 && chars.peek() == Some(&'}')
}
