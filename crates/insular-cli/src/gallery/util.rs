//! Shared response and escaping helpers for the gallery server.

use axum::{
    body::Body,
    http::{HeaderValue, Response, StatusCode, header},
};

pub(super) fn response(
    status: StatusCode,
    content_type: Option<&'static str>,
    body: Body,
) -> Response<Body> {
    let mut response = Response::new(body);
    *response.status_mut() = status;

    if let Some(content_type) = content_type {
        response
            .headers_mut()
            .insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
    }

    response
}

pub(super) fn forbidden_response() -> Response<Body> {
    response(StatusCode::FORBIDDEN, None, Body::from("Forbidden"))
}

pub(super) fn not_found_response() -> Response<Body> {
    response(StatusCode::NOT_FOUND, None, Body::from("Not found"))
}

/// Escape a small set of HTML characters for insertion into the gallery UI.
pub(crate) fn html_escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('\"', "&quot;")
        .replace('\'', "&#39;")
}

/// Percent-encode a relative URL path while preserving `/` separators.
pub(super) fn escape_href_path(path: &str) -> String {
    let mut out = String::with_capacity(path.len());

    for byte in path.bytes() {
        let is_unreserved =
            byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~');

        if is_unreserved || byte == b'/' {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }

    out
}

/// Escape a JavaScript payload so it can be embedded inside an inline
/// `<script>` element without being interpreted as HTML markup.
///
/// The only sequences that can break out of a script block are `</script>`
/// (case-insensitive) and `<!--`; escaping them is sufficient because the
/// browser's HTML parser runs before the JS parser.
pub(crate) fn escape_inline_script(js: &str) -> String {
    let lower = js.to_ascii_lowercase();
    let mut out = String::with_capacity(js.len());
    let mut i = 0;

    while let Some(c) = js[i..].chars().next() {
        if lower[i..].starts_with("</script>") {
            out.push_str("<\\/script>");
            i += "</script>".len();
        } else if lower[i..].starts_with("<!--") {
            out.push_str("<\\!--");
            i += "<!--".len();
        } else {
            out.push(c);
            i += c.len_utf8();
        }
    }
    out
}
