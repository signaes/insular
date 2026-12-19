//! Templates emitted for newly generated components.

pub(super) fn html_template(name: &str) -> String {
    format!("<div class=\"{name}\">\n  <p>{{{{ message }}}}</p>\n</div>\n")
}

pub(super) fn css_template(name: &str) -> String {
    format!(
        ".{name} {{\n\
         border: 1px solid var(--{name}-border-color, var(--color-border));\n\
         box-shadow: 0 0 0 0 var(--{name}-shadow-color, rgba(0, 0, 0, 0));\n\
         color: var(--{name}-color, var(--color-text-primary));\n\
         background-color: var(--{name}-bg, var(--color-surface-primary));\n\
         border-radius: var(--{name}-radius, var(--radius-md));\n\
         padding: var(--{name}-padding, var(--spacing-md));\n\
         font-size: var(--{name}-font-size, var(--font-size-md));\n}}\n"
    )
}

pub(super) fn plain_js_template(name: &str) -> String {
    format!("// Client-side behavior for `{name}`.\n")
}

pub(super) fn plain_ts_template(name: &str) -> String {
    format!("// Client-side behavior for `{name}`.\n")
}

pub(super) fn island_js_template() -> String {
    "export default {\n  init: () => [{}, { tag: 'none' }],\n};\n".to_string()
}

pub(super) fn island_ts_template() -> String {
    "export default {\n  init: (): [Record<string, unknown>, { tag: 'none' }] => [{}, { tag: 'none' }],\n};\n".to_string()
}

pub(super) fn preview_json(name: &str) -> String {
    format!("{{\"message\":\"Hello from {name}!\"}}\n")
}

pub(super) fn test_json() -> String {
    "{\"props\":{\"message\":\"Hello from the test fixture!\"}}\n".to_string()
}
