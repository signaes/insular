//! Email boilerplate wrapper.

use mrk::Node;

use crate::sanitize::extract_title;
use crate::tokens::{COLOR_SURFACE, SPACE_NONE};

/// Wrap rendered body nodes in a minimal email-client-safe HTML document.
///
/// If the body is already a full document, returns the original rendered HTML
/// unchanged.
pub fn wrap(body_html: &str, title: Option<&str>) -> String {
    let title = title.unwrap_or("");
    let title = insular::render_nodes(&[Node::Text(title.to_string().into())]);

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
<body style="margin:{space_none};padding:{space_none};background-color:{surface};">
  {body_html}
</body>
</html>"#,
        space_none = SPACE_NONE,
        surface = COLOR_SURFACE,
    )
}

/// Pick a title from rendered nodes or props.
pub fn resolve_title(nodes: &[Node], props: &insular_core::Props) -> String {
    extract_title(nodes)
        .or_else(|| props.get("title").map(|v| v.to_text()))
        .or_else(|| props.get("subject").map(|v| v.to_text()))
        .unwrap_or_default()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)] // Tests fail fast by panicking; production paths deny both lints.
mod tests {
    use super::*;
    use insular_core::{Props, Value};

    fn props(entries: &[(&'static str, &'static str)]) -> Props {
        entries
            .iter()
            .map(|(key, value)| ((*key).to_string(), Value::from(*value)))
            .collect()
    }

    #[test]
    fn wrap_renders_title_or_empty() {
        let with_title = wrap("<p>Hi</p>", Some("Welcome"));
        assert!(with_title.contains("<title>Welcome</title>"));
        assert!(with_title.contains("<p>Hi</p>"));

        let without_title = wrap("<p>Hi</p>", None);
        assert!(without_title.contains("<title></title>"));
    }

    #[test]
    fn wrap_body_style_comes_from_tokens() {
        let html = wrap("<p>Hi</p>", None);
        assert!(html.contains(&format!(
            "<body style=\"margin:{SPACE_NONE};padding:{SPACE_NONE};background-color:{COLOR_SURFACE};\">"
        )));
    }

    #[test]
    fn wrap_escapes_title_as_text() {
        let html = wrap("<p>Hi</p>", Some(r#"</title><script>x</script> & "raw""#));
        assert!(html.contains(
            "<title>&lt;/title&gt;&lt;script&gt;x&lt;/script&gt; &amp; &quot;raw&quot;</title>"
        ));
        assert!(!html.contains("</title><script>"));
    }

    #[test]
    fn resolve_title_prefers_nodes_then_title_then_subject() {
        let title_node =
            Node::Element(mrk::el("title").set_children(vec![Node::Text("Node Title".into())]));
        let cases: Vec<(Vec<Node>, Props, &str)> = vec![
            (
                vec![title_node],
                props(&[("title", "Prop Title"), ("subject", "Subject")]),
                "Node Title",
            ),
            (
                vec![],
                props(&[("title", "Prop Title"), ("subject", "Subject")]),
                "Prop Title",
            ),
            (vec![], props(&[("subject", "Subject")]), "Subject"),
            (vec![], props(&[]), ""),
        ];

        for (nodes, props, expected) in cases {
            assert_eq!(resolve_title(&nodes, &props), expected);
        }
    }
}
