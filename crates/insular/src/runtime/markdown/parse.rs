use super::*;

#[cfg(feature = "site")]
use std::cell::RefCell;
#[cfg(feature = "site")]
use std::fmt;
#[cfg(feature = "site")]
use std::rc::Rc;

#[cfg(feature = "site")]
use pulldown_cmark::{Event, Options, Parser};

/// Parse a markdown source file.
///
/// Returns an error with `file:line:col` pointing at the frontmatter if the
/// YAML cannot be parsed.
pub fn parse(source: &str, path: &Path) -> Result<ParsedMarkdown, Diagnostic> {
    #[cfg(feature = "site")]
    {
        let (frontmatter_source, body, body_start) = split_frontmatter(source);

        let frontmatter = match frontmatter_source {
            Some(source) => parse_frontmatter(source, path)?,
            None => BTreeMap::new(),
        };

        let body_html = markdown_to_html(body);
        let (body_line_offset, body_column_offset) = body_offsets(source, body_start);

        Ok(ParsedMarkdown {
            frontmatter,
            body_markdown: body.to_string(),
            body_html,
            body_line_offset,
            body_column_offset,
        })
    }

    #[cfg(not(feature = "site"))]
    {
        let _ = source;
        Err(Diagnostic::new(
            path,
            1,
            1,
            "markdown parsing requires the `site` feature",
        ))
    }
}

/// Render markdown to HTML with the enabled CommonMark extensions.
#[cfg(feature = "site")]
pub fn markdown_to_html(markdown: &str) -> String {
    markdown_to_html_with_map(markdown).0
}

/// Render markdown to HTML and record the source range of each event.
#[cfg(feature = "site")]
pub(crate) fn markdown_to_html_with_map(markdown: &str) -> (String, MarkdownSourceMap) {
    let mut options = Options::empty();
    options.insert(Options::ENABLE_TABLES);
    options.insert(Options::ENABLE_STRIKETHROUGH);
    options.insert(Options::ENABLE_TASKLISTS);

    let output = Rc::new(RefCell::new(String::new()));
    let segments = Rc::new(RefCell::new(Vec::new()));
    let writer = SharedWriter(Rc::clone(&output));
    let iter = TrackingIter {
        inner: Parser::new_ext(markdown, options).into_offset_iter(),
        output: Rc::clone(&output),
        segments: Rc::clone(&segments),
        current: None,
        marker: std::marker::PhantomData,
    };

    let _ = pulldown_cmark::html::write_html_fmt(writer, iter);

    let html = output.borrow().clone();
    let segments = segments.borrow().clone();
    (html, MarkdownSourceMap::from_segments(segments))
}

#[cfg(feature = "site")]
struct SharedWriter(Rc<RefCell<String>>);

#[cfg(feature = "site")]
impl fmt::Write for SharedWriter {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        self.0.borrow_mut().push_str(text);
        Ok(())
    }
}

#[cfg(feature = "site")]
struct TrackingIter<'a, I> {
    inner: I,
    output: Rc<RefCell<String>>,
    segments: Rc<RefCell<Vec<SourceSegment>>>,
    current: Option<(usize, std::ops::Range<usize>)>,
    marker: std::marker::PhantomData<Event<'a>>,
}

#[cfg(feature = "site")]
impl<'a, I> Iterator for TrackingIter<'a, I>
where
    I: Iterator<Item = (Event<'a>, std::ops::Range<usize>)>,
{
    type Item = Event<'a>;

    fn next(&mut self) -> Option<Self::Item> {
        let length = self.output.borrow().len();

        if let Some((start, range)) = self.current.take() {
            self.segments.borrow_mut().push(SourceSegment {
                out_start: start,
                out_end: length,
                md_start: range.start,
                md_end: range.end,
            });
        }

        let (event, range) = self.inner.next()?;
        let start = self.output.borrow().len();
        self.current = Some((start, range));
        Some(event)
    }
}

/// Rewrite every image/link URL in a markdown body using `rewrite_url`.
///
/// The returned string is still markdown; render it with `markdown_to_html`
/// afterwards.
#[cfg(feature = "site")]
pub fn rewrite_urls(markdown: &str, mut rewrite_url: impl FnMut(&str) -> String) -> String {
    let mut options = Options::empty();
    options.insert(Options::ENABLE_TABLES);
    options.insert(Options::ENABLE_STRIKETHROUGH);
    options.insert(Options::ENABLE_TASKLISTS);

    let parser = Parser::new_ext(markdown, options);
    let mut out = String::with_capacity(markdown.len());
    let mut last_end = 0;

    for (event, range) in parser.into_offset_iter() {
        let Some((start, end, url)) = link_range_for_event(&event, range, markdown) else {
            continue;
        };

        out.push_str(&markdown[last_end..start]);
        out.push_str(&rewrite_url(url));
        last_end = end;
    }

    out.push_str(&markdown[last_end..]);
    out
}

#[cfg(feature = "site")]
fn link_range_for_event<'a>(
    event: &'a pulldown_cmark::Event<'_>,
    range: std::ops::Range<usize>,
    markdown: &str,
) -> Option<(usize, usize, &'a str)> {
    let pulldown_cmark::Event::Start(tag) = event else {
        return None;
    };

    link_tag_range(tag, range, markdown)
}

#[cfg(feature = "site")]
fn split_frontmatter(source: &str) -> (Option<&str>, &str, usize) {
    if !source.starts_with("---") {
        return (None, source, 0);
    }

    let after_open = &source[3..];
    let Some(close_pos) = find_frontmatter_close(after_open) else {
        return (None, source, 0);
    };

    let frontmatter = &after_open[..close_pos];
    let body_start = 3 + close_pos + 3;
    let body = if body_start >= source.len() {
        ""
    } else {
        &source[body_start..]
    };

    (Some(frontmatter), body, body_start)
}

#[cfg(feature = "site")]
fn body_offsets(source: &str, body_start: usize) -> (usize, usize) {
    let prefix = &source[..body_start];
    let line_offset = prefix.matches('\n').count();
    let last_line = prefix.rsplit('\n').next().unwrap_or("");
    let column_offset = last_line.chars().count();
    (line_offset, column_offset)
}

#[cfg(feature = "site")]
fn find_frontmatter_close(text: &str) -> Option<usize> {
    for (i, ch) in text.char_indices() {
        if !is_frontmatter_delimiter(text, i, ch) {
            continue;
        }

        let after = i + 3;

        if ends_frontmatter_delimiter(text, after) {
            return Some(i);
        }
    }
    None
}

#[cfg(feature = "site")]
fn is_frontmatter_delimiter(text: &str, index: usize, ch: char) -> bool {
    ch == '-' && text[index..].starts_with("---")
}

#[cfg(feature = "site")]
fn ends_frontmatter_delimiter(text: &str, after: usize) -> bool {
    after == text.len() || text[after..].starts_with('\n')
}

#[cfg(feature = "site")]
fn parse_frontmatter(source: &str, path: &Path) -> Result<BTreeMap<String, Value>, Diagnostic> {
    let trimmed = source.trim_start_matches('\n');
    let value: yaml_serde::Value = yaml_serde::from_str(trimmed)
        .map_err(|err| Diagnostic::new(path, 1, 1, format!("invalid YAML frontmatter: {err}")))?;

    let yaml_serde::Value::Mapping(mapping) = value else {
        return Err(Diagnostic::new(
            path,
            1,
            1,
            "YAML frontmatter must be an object",
        ));
    };

    let mut out = BTreeMap::new();

    for (key, val) in mapping {
        let yaml_serde::Value::String(key) = key else {
            continue;
        };
        out.insert(key, yaml_to_value(val));
    }

    Ok(out)
}

#[cfg(feature = "site")]
fn yaml_to_value(value: yaml_serde::Value) -> Value {
    match value {
        yaml_serde::Value::Null => Value::Null,
        yaml_serde::Value::Bool(b) => Value::Bool(b),
        yaml_serde::Value::Number(n) => match n.as_i64() {
            Some(i) => Value::Int(i),
            None => n.as_f64().map(Value::Float).unwrap_or(Value::Null),
        },
        yaml_serde::Value::String(s) => Value::from(s),
        yaml_serde::Value::Sequence(seq) => {
            Value::List(seq.into_iter().map(yaml_to_value).collect())
        }
        yaml_serde::Value::Mapping(map) => Value::Map(
            map.into_iter()
                .filter_map(|(k, v)| match k {
                    yaml_serde::Value::String(s) => Some((s, yaml_to_value(v))),
                    _ => None,
                })
                .collect(),
        ),
        yaml_serde::Value::Tagged(tagged) => yaml_to_value(tagged.value),
    }
}

#[cfg(feature = "site")]
fn link_tag_range<'a>(
    tag: &'a pulldown_cmark::Tag<'_>,
    range: std::ops::Range<usize>,
    markdown: &str,
) -> Option<(usize, usize, &'a str)> {
    let (url, link_range) = match tag {
        pulldown_cmark::Tag::Link { dest_url, .. } => (dest_url.as_ref(), range),
        pulldown_cmark::Tag::Image { dest_url, .. } => (dest_url.as_ref(), range),
        _ => return None,
    };

    let link_text = &markdown[link_range.start..link_range.end];
    let url_start = link_text.find(url)?;
    let absolute_start = link_range.start + url_start;
    Some((absolute_start, absolute_start + url.len(), url))
}
