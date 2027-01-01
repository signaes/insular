use super::*;

const MOTION_REDUCED_STYLE: &str = "@media (prefers-reduced-motion: reduce){[data-insular-motion]:not([data-insular-motion-ready]){opacity:1!important;transform:none!important}[data-insular-motion][data-insular-motion-draw]:not([data-insular-motion-ready]){stroke-dashoffset:var(--insular-motion-dash-to,0)!important}[data-insular-motion][data-insular-motion-follow]:not([data-insular-motion-ready]){offset-distance:var(--insular-motion-path-to,100%)!important}}";
const MOTION_NOSCRIPT_STYLE: &str = "[data-insular-motion]{opacity:1!important;transform:none!important}[data-insular-motion][data-insular-motion-draw]{stroke-dashoffset:var(--insular-motion-dash-to,0)!important}[data-insular-motion][data-insular-motion-follow]{offset-distance:var(--insular-motion-path-to,100%)!important}";

/// Inject the reduced-motion and no-JavaScript safety style block into a page.
///
/// The initial inline style keeps server-rendered motion elements at their
/// start state; this block makes them visible when JavaScript is unavailable
/// or the visitor prefers reduced motion.
pub fn inject_motion_styles(html: &str) -> String {
    let mut result = html.to_string();
    let styles = format!(
        "<style>{MOTION_REDUCED_STYLE}</style><noscript><style>{MOTION_NOSCRIPT_STYLE}</style></noscript>"
    );

    if let Some(pos) = result.to_ascii_lowercase().find("</head>") {
        result.insert_str(pos, &styles);
    } else {
        result.insert_str(0, &styles);
    }

    result
}

/// Inject the generated stylesheet-mode motion rules as a `<style>` element.
///
/// The block is inserted right after the `<head>` opening tag (or before
/// `</head>`, or prepended for fragments) so author stylesheets linked later
/// in the head can override initial motion values by source order. An empty
/// style set returns the HTML unchanged.
pub fn inject_motion_rule_styles(html: &str, styles: &MotionStyles) -> String {
    if styles.is_empty() {
        return html.to_string();
    }

    let tag = format!("<style data-insular-motion-rules>{}</style>", styles.css());
    let lower = html.to_ascii_lowercase();

    if let Some(pos) = head_open_end(&lower) {
        let mut result = html.to_string();
        result.insert_str(pos, &tag);
        return result;
    }

    if let Some(pos) = lower.find("</head>") {
        let mut result = html.to_string();
        result.insert_str(pos, &tag);
        return result;
    }

    format!("{tag}{html}")
}

fn head_open_end(lower: &str) -> Option<usize> {
    let mut search = 0;

    while let Some(relative) = lower[search..].find("<head") {
        let start = search + relative;
        let after = start + "<head".len();
        let boundary = lower
            .as_bytes()
            .get(after)
            .is_some_and(|byte| byte.is_ascii_whitespace() || *byte == b'>');

        if boundary && let Some(close) = lower[after..].find('>') {
            return Some(after + close + 1);
        }

        search = after;
    }

    None
}

/// Insert generated motion rules into a rendered node tree's head.
///
/// The `<style data-insular-motion-rules>` element is inserted as the first
/// child of the first `<head>` so later author stylesheets win by source
/// order, or prepended to the top-level nodes for fragments. An empty style
/// set returns the tree unchanged.
pub fn inject_motion_rule_styles_nodes(
    nodes: &[mrk::Node],
    styles: &MotionStyles,
) -> Vec<mrk::Node> {
    if styles.is_empty() {
        return nodes.to_vec();
    }

    let style = mrk::Node::Element(
        mrk::Element::new("style")
            .append_attrs(vec![mrk::attr("data-insular-motion-rules")])
            .set_children(vec![mrk::Node::Raw(styles.css().into())]),
    );
    let mut result = nodes.to_vec();

    if !insert_into_head(&mut result, std::slice::from_ref(&style)) {
        result.insert(0, style);
    }

    result
}

/// Inject a `<script type="module" src="<src>"></script>` tag before `</body>`.
pub fn inject_motion_script(html: &str, src: &str) -> String {
    let tag = format!(r#"<script type="module" src="{src}"></script>"#);
    let body_lower = html.to_ascii_lowercase();

    if let Some(pos) = body_lower.find("</body>") {
        let mut result = html.to_string();
        result.insert_str(pos, &tag);
        result
    } else {
        format!("{html}{tag}")
    }
}

/// Insert the motion safety style element into a rendered node tree's head.
pub fn inject_motion_styles_nodes(nodes: &[mrk::Node]) -> Vec<mrk::Node> {
    let style = mrk::Node::Element(
        mrk::Element::new("style")
            .append_attrs(vec![mrk::attr("data-insular-motion-styles")])
            .set_children(vec![mrk::Node::Raw(MOTION_REDUCED_STYLE.into())]),
    );
    let noscript = mrk::Node::Element(mrk::Element::new("noscript").set_children(
        vec![mrk::Node::Element(mrk::Element::new("style").set_children(
            vec![mrk::Node::Raw(MOTION_NOSCRIPT_STYLE.into())],
        ))],
    ));
    let mut result = nodes.to_vec();

    if !insert_into_head(&mut result, &[style.clone(), noscript.clone()]) {
        result.insert(0, style);
        result.insert(1, noscript);
    }

    result
}

/// Append a module script element for the motion bundle into a node tree.
pub fn inject_motion_script_nodes(
    nodes: &[mrk::Node],
    usage: &MotionUsage,
    src: &str,
) -> Vec<mrk::Node> {
    if usage.is_empty() {
        return nodes.to_vec();
    }

    let script = mrk::Element::new("script").append_attrs(vec![
        mrk::attr("type").value("module"),
        mrk::attr("src").value(src.to_string()),
    ]);
    let mut result = nodes.to_vec();

    if !append_into_body(&mut result, &mrk::Node::Element(script.clone())) {
        result.push(mrk::Node::Element(script));
    }

    result
}

fn insert_into_head(nodes: &mut [mrk::Node], additions: &[mrk::Node]) -> bool {
    for node in nodes {
        let mrk::Node::Element(el) = node else {
            continue;
        };

        if el.name.as_str().eq_ignore_ascii_case("head") {
            for addition in additions.iter().rev() {
                el.children.insert(0, addition.clone());
            }
            return true;
        }

        if insert_into_head(&mut el.children, additions) {
            return true;
        }
    }

    false
}

fn append_into_body(nodes: &mut [mrk::Node], script: &mrk::Node) -> bool {
    for node in nodes {
        let mrk::Node::Element(el) = node else {
            continue;
        };

        if el.name.as_str().eq_ignore_ascii_case("body") {
            el.children.push(script.clone());
            return true;
        }

        if append_into_body(&mut el.children, script) {
            return true;
        }
    }

    false
}
