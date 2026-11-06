//! The `insular component generate` command.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

/// Run `insular component generate <name>`.
pub fn run(
    name: &str,
    components_dir: Option<&Path>,
    flat: bool,
    no_js: bool,
    no_css: bool,
    island: bool,
    ts: bool,
) -> ExitCode {
    let components_dir = components_dir
        .map(Path::to_path_buf)
        .unwrap_or_else(default_components_dir);

    if let Err(err) = generate_component(name, &components_dir, flat, no_js, no_css, island, ts) {
        eprintln!("error: {err}");
        return ExitCode::FAILURE;
    }

    ExitCode::SUCCESS
}

fn default_components_dir() -> PathBuf {
    if Path::new("components").is_dir() {
        PathBuf::from("components")
    } else {
        PathBuf::from(".")
    }
}

fn generate_component(
    name: &str,
    components_dir: &Path,
    flat: bool,
    no_js: bool,
    no_css: bool,
    island: bool,
    ts: bool,
) -> Result<(), String> {
    validate_name(name)?;

    if island && no_js {
        return Err("--island cannot be used with --no-js".to_string());
    }

    if ts && no_js {
        return Err("--ts cannot be used with --no-js".to_string());
    }

    let include_css = !no_css;
    let js_ext = if ts { "ts" } else { "js" };

    let (html_path, css_path, js_path, preview_path, test_path) = if flat {
        let base = components_dir.join(name);
        (
            base.with_extension("html"),
            base.with_extension("css"),
            base.with_extension(js_ext),
            base.with_extension("preview.json"),
            components_dir
                .join("tests")
                .join(name)
                .join("default.test.json"),
        )
    } else {
        let dir = components_dir.join(name);
        (
            dir.join(format!("{name}.html")),
            dir.join(format!("{name}.css")),
            dir.join(format!("{name}.{js_ext}")),
            dir.join(format!("{name}.preview.json")),
            dir.join("tests").join("default.test.json"),
        )
    };

    ensure_parent(&html_path)?;
    ensure_parent(&test_path)?;

    write_if_missing(&html_path, &html_template(name))?;
    write_if_missing(&preview_path, &preview_json(name))?;
    write_if_missing(&test_path, &test_json())?;

    if include_css {
        write_if_missing(&css_path, &css_template(name))?;
    }

    if island {
        if ts {
            write_if_missing(&js_path, &island_ts_template())?;
        } else {
            write_if_missing(&js_path, &island_js_template())?;
        }
    } else if !no_js {
        if ts {
            write_if_missing(&js_path, &plain_ts_template(name))?;
        } else {
            write_if_missing(&js_path, &plain_js_template(name))?;
        }
    }

    println!(
        "Generated component `{name}` in `{}`",
        components_dir.display()
    );
    Ok(())
}

fn validate_name(name: &str) -> Result<(), String> {
    if name.is_empty() {
        return Err("component name must not be empty".to_string());
    }

    if name
        .chars()
        .any(|c| c.is_whitespace() || c == '/' || c == '\\')
    {
        return Err(format!("invalid component name `{name}`"));
    }

    let lower = name.to_ascii_lowercase();

    if lower.starts_with("insular-") {
        return Err(format!("`{name}` uses a reserved `insular-` prefix"));
    }

    if lower == "slot" || lower == "template" {
        return Err(format!("`{name}` is a reserved name"));
    }

    if STANDARD_HTML_ELEMENTS.contains(&lower.as_str()) {
        return Err(format!(
            "`{name}` collides with a standard HTML element; choose a different name"
        ));
    }

    Ok(())
}

fn ensure_parent(path: &Path) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|err| format!("cannot create `{}`: {err}", parent.display()))?;
    }
    Ok(())
}

fn write_if_missing(path: &Path, content: &str) -> Result<(), String> {
    if path.exists() {
        return Err(format!("file already exists: {}", path.display()));
    }
    std::fs::write(path, content).map_err(|err| format!("cannot write `{}`: {err}", path.display()))
}

fn html_template(name: &str) -> String {
    format!("<div class=\"{name}\">\n  <p>{{{{ message }}}}</p>\n</div>\n")
}

fn css_template(name: &str) -> String {
    format!(".{name} {{\n  /* component styles */\n}}\n")
}

fn plain_js_template(name: &str) -> String {
    format!("// Client-side behavior for `{name}`.\n")
}

fn plain_ts_template(name: &str) -> String {
    format!("// Client-side behavior for `{name}`.\n")
}

fn island_js_template() -> String {
    "export default {\n  init: () => [{}, { tag: 'none' }],\n};\n".to_string()
}

fn island_ts_template() -> String {
    "export default {\n  init: (): [Record<string, unknown>, { tag: 'none' }] => [{}, { tag: 'none' }],\n};\n".to_string()
}

fn preview_json(name: &str) -> String {
    format!("{{\"message\":\"Hello from {name}!\"}}\n")
}

fn test_json() -> String {
    "{\"props\":{\"message\":\"Hello from the test fixture!\"}}\n".to_string()
}

const STANDARD_HTML_ELEMENTS: &[&str] = &[
    "a",
    "abbr",
    "address",
    "area",
    "article",
    "aside",
    "audio",
    "b",
    "base",
    "bdi",
    "bdo",
    "blockquote",
    "body",
    "br",
    "button",
    "canvas",
    "caption",
    "cite",
    "code",
    "col",
    "colgroup",
    "data",
    "datalist",
    "dd",
    "del",
    "details",
    "dfn",
    "dialog",
    "div",
    "dl",
    "dt",
    "em",
    "embed",
    "fieldset",
    "figcaption",
    "figure",
    "footer",
    "form",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "head",
    "header",
    "hgroup",
    "hr",
    "html",
    "i",
    "iframe",
    "img",
    "input",
    "ins",
    "kbd",
    "label",
    "legend",
    "li",
    "link",
    "main",
    "map",
    "mark",
    "math",
    "menu",
    "menuitem",
    "meta",
    "meter",
    "nav",
    "noscript",
    "object",
    "ol",
    "optgroup",
    "option",
    "output",
    "p",
    "param",
    "picture",
    "pre",
    "progress",
    "q",
    "rp",
    "rt",
    "ruby",
    "s",
    "samp",
    "script",
    "search",
    "section",
    "select",
    "slot",
    "small",
    "source",
    "span",
    "strong",
    "style",
    "sub",
    "summary",
    "sup",
    "svg",
    "table",
    "tbody",
    "td",
    "template",
    "textarea",
    "tfoot",
    "th",
    "thead",
    "time",
    "title",
    "tr",
    "track",
    "u",
    "ul",
    "var",
    "video",
    "wbr",
];

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_dir() -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!("insular_generate_{n}"));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn generates_directory_component() {
        let dir = temp_dir();
        generate_component("my-card", &dir, false, false, false, false, false).unwrap();

        assert!(dir.join("my-card/my-card.html").is_file());
        assert!(dir.join("my-card/my-card.css").is_file());
        assert!(dir.join("my-card/my-card.js").is_file());
        assert!(dir.join("my-card/my-card.preview.json").is_file());
        assert!(dir.join("my-card/tests/default.test.json").is_file());
    }

    #[test]
    fn generates_flat_component() {
        let dir = temp_dir();
        generate_component("my-card", &dir, true, false, false, false, false).unwrap();

        assert!(dir.join("my-card.html").is_file());
        assert!(dir.join("my-card.css").is_file());
        assert!(dir.join("my-card.js").is_file());
        assert!(dir.join("my-card.preview.json").is_file());
        assert!(dir.join("tests/my-card/default.test.json").is_file());
    }

    #[test]
    fn no_css_skips_stylesheet() {
        let dir = temp_dir();
        generate_component("my-card", &dir, false, false, true, false, false).unwrap();

        assert!(dir.join("my-card/my-card.html").is_file());
        assert!(!dir.join("my-card/my-card.css").exists());
    }

    #[test]
    fn no_js_skips_script() {
        let dir = temp_dir();
        generate_component("my-card", &dir, false, true, false, false, false).unwrap();

        assert!(dir.join("my-card/my-card.html").is_file());
        assert!(!dir.join("my-card/my-card.js").exists());
    }

    #[test]
    fn island_creates_island_module() {
        let dir = temp_dir();
        generate_component("my-card", &dir, false, false, false, true, false).unwrap();

        let js = std::fs::read_to_string(dir.join("my-card/my-card.js")).unwrap();
        assert!(js.contains("init: () => [{}, { tag: 'none' }]"));
    }

    #[test]
    fn rejects_html_element_name() {
        let dir = temp_dir();
        let err =
            generate_component("button", &dir, false, false, false, false, false).unwrap_err();
        assert!(err.contains("standard HTML element"));
    }

    #[test]
    fn rejects_reserved_name() {
        let dir = temp_dir();
        let err = generate_component("slot", &dir, false, false, false, false, false).unwrap_err();
        assert!(err.contains("reserved"));
    }

    #[test]
    fn rejects_existing_file() {
        let dir = temp_dir();
        std::fs::create_dir_all(dir.join("my-card")).unwrap();
        std::fs::write(dir.join("my-card/my-card.html"), "existing").unwrap();

        let err =
            generate_component("my-card", &dir, false, false, false, false, false).unwrap_err();
        assert!(err.contains("already exists"));
    }

    #[test]
    fn generates_typescript_component() {
        let dir = temp_dir();
        generate_component("my-card", &dir, false, false, false, false, true).unwrap();

        assert!(dir.join("my-card/my-card.html").is_file());
        assert!(dir.join("my-card/my-card.ts").is_file());
        assert!(!dir.join("my-card/my-card.js").exists());
    }

    #[test]
    fn generates_typescript_island_component() {
        let dir = temp_dir();
        generate_component("my-card", &dir, false, false, false, true, true).unwrap();

        let ts = std::fs::read_to_string(dir.join("my-card/my-card.ts")).unwrap();
        assert!(ts.contains("Record<string, unknown>"));
    }

    #[test]
    fn rejects_ts_with_no_js() {
        let dir = temp_dir();
        let err = generate_component("my-card", &dir, false, true, false, false, true).unwrap_err();
        assert!(err.contains("--ts cannot be used with --no-js"));
    }
}
