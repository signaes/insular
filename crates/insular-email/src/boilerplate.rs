//! Email boilerplate wrapper.

use mrk::Node;

use crate::sanitize::extract_title;

/// Wrap rendered body nodes in a minimal email-client-safe HTML document.
///
/// If the body is already a full document, returns the original rendered HTML
/// unchanged.
pub fn wrap(body_html: &str, title: Option<&str>) -> String {
    let title = title.unwrap_or("");

    format!(
        r#"<!DOCTYPE html PUBLIC "-//W3C//DTD XHTML 1.0 Transitional//EN" "http://www.w3.org/TR/xhtml1/DTD/xhtml1-transitional.dtd">
<html xmlns="http://www.w3.org/1999/xhtml" lang="en">
<head>
  <meta http-equiv="Content-Type" content="text/html; charset=UTF-8" />
  <meta name="viewport" content="width=device-width, initial-scale=1.0" />
  <title>{title}</title>
  <!--[if mso]>
  <noscript>
    <xml>
      <o:OfficeDocumentSettings>
        <o:PixelsPerInch>96</o:PixelsPerInch>
      </o:OfficeDocumentSettings>
    </xml>
  </noscript>
  <![endif]-->
</head>
<body style="margin:0;padding:0;background-color:#ffffff;">
  {body_html}
</body>
</html>"#
    )
}

/// Pick a title from rendered nodes or props.
pub fn resolve_title(nodes: &[Node], props: &insular_core::Props) -> String {
    extract_title(nodes)
        .or_else(|| props.get("title").map(|v| v.to_text()))
        .or_else(|| props.get("subject").map(|v| v.to_text()))
        .unwrap_or_default()
}
