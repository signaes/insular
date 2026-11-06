//! The `insular component generate` command.

use std::path::Path;
use std::process::ExitCode;

use insular_core::template::validate_tag_name;
use serde::Serialize;

use crate::output::Output;

/// Structured output for `insular component generate`.
#[derive(Serialize)]
struct GenerateResult {
    ok: bool,
    name: String,
    components_dir: String,
    flat: bool,
}

/// Options for `insular component generate`.
#[derive(Debug, Default, Clone, Copy)]
pub struct GenerateOptions {
    /// Create a flat component instead of a directory component.
    pub flat: bool,

    /// Skip generating a script file.
    pub no_js: bool,

    /// Skip generating a stylesheet.
    pub no_css: bool,

    /// Generate an island component with client-side state.
    pub island: bool,

    /// Generate TypeScript instead of JavaScript.
    pub ts: bool,

    /// Print what would happen without writing files.
    pub dry_run: bool,
}

/// Run `insular component generate <name>`.
pub fn run(name: &str, components_dir: &Path, options: GenerateOptions, out: Output) -> ExitCode {
    if let Err(err) = generate_component(name, components_dir, options, out) {
        out.error(&err);
        return ExitCode::FAILURE;
    }

    ExitCode::SUCCESS
}

fn generate_component(
    name: &str,
    components_dir: &Path,
    options: GenerateOptions,
    out: Output,
) -> Result<(), String> {
    let GenerateOptions {
        flat,
        no_js,
        no_css,
        island,
        ts,
        dry_run,
    } = options;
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

    if !dry_run {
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
    }

    let verb = if dry_run {
        "Would generate"
    } else {
        "Generated"
    };
    out.print(
        &format!(
            "{verb} component `{name}` in `{}`",
            components_dir.display()
        ),
        &GenerateResult {
            ok: true,
            name: name.to_string(),
            components_dir: components_dir.display().to_string(),
            flat,
        },
    );
    Ok(())
}

fn validate_name(name: &str) -> Result<(), String> {
    validate_tag_name(name).map_err(|message| format!("invalid component name `{name}`: {message}"))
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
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
        generate_component("my-card", &dir, GenerateOptions::default(), Output::Text).unwrap();

        assert!(dir.join("my-card/my-card.html").is_file());
        assert!(dir.join("my-card/my-card.css").is_file());
        assert!(dir.join("my-card/my-card.js").is_file());
        assert!(dir.join("my-card/my-card.preview.json").is_file());
        assert!(dir.join("my-card/tests/default.test.json").is_file());
    }

    #[test]
    fn generates_flat_component() {
        let dir = temp_dir();
        generate_component(
            "my-card",
            &dir,
            GenerateOptions {
                flat: true,
                ..GenerateOptions::default()
            },
            Output::Text,
        )
        .unwrap();

        assert!(dir.join("my-card.html").is_file());
        assert!(dir.join("my-card.css").is_file());
        assert!(dir.join("my-card.js").is_file());
        assert!(dir.join("my-card.preview.json").is_file());
        assert!(dir.join("tests/my-card/default.test.json").is_file());
    }

    #[test]
    fn no_css_skips_stylesheet() {
        let dir = temp_dir();
        generate_component(
            "my-card",
            &dir,
            GenerateOptions {
                no_css: true,
                ..GenerateOptions::default()
            },
            Output::Text,
        )
        .unwrap();

        assert!(dir.join("my-card/my-card.html").is_file());
        assert!(!dir.join("my-card/my-card.css").exists());
    }

    #[test]
    fn no_js_skips_script() {
        let dir = temp_dir();
        generate_component(
            "my-card",
            &dir,
            GenerateOptions {
                no_js: true,
                ..GenerateOptions::default()
            },
            Output::Text,
        )
        .unwrap();

        assert!(dir.join("my-card/my-card.html").is_file());
        assert!(!dir.join("my-card/my-card.js").exists());
    }

    #[test]
    fn island_creates_island_module() {
        let dir = temp_dir();
        generate_component(
            "my-card",
            &dir,
            GenerateOptions {
                island: true,
                ..GenerateOptions::default()
            },
            Output::Text,
        )
        .unwrap();

        let js = std::fs::read_to_string(dir.join("my-card/my-card.js")).unwrap();
        assert!(js.contains("init: () => [{}, { tag: 'none' }]"));
    }

    #[test]
    fn rejects_html_element_name() {
        let dir = temp_dir();
        let err = generate_component("button", &dir, GenerateOptions::default(), Output::Text)
            .unwrap_err();
        assert!(err.contains("standard HTML element"));
    }

    #[test]
    fn rejects_reserved_name() {
        let dir = temp_dir();
        let err =
            generate_component("slot", &dir, GenerateOptions::default(), Output::Text).unwrap_err();
        assert!(err.contains("reserved"));
    }

    #[test]
    fn rejects_existing_file() {
        let dir = temp_dir();
        std::fs::create_dir_all(dir.join("my-card")).unwrap();
        std::fs::write(dir.join("my-card/my-card.html"), "existing").unwrap();

        let err = generate_component("my-card", &dir, GenerateOptions::default(), Output::Text)
            .unwrap_err();
        assert!(err.contains("already exists"));
    }

    #[test]
    fn generated_css_uses_token_convention() {
        let dir = temp_dir();
        generate_component("my-card", &dir, GenerateOptions::default(), Output::Text).unwrap();

        let css = std::fs::read_to_string(dir.join("my-card/my-card.css")).unwrap();
        assert!(css.contains("--my-card-color"));
        assert!(css.contains("var(--color-text-primary)"));
        assert!(css.contains("--my-card-bg"));
        assert!(css.contains("var(--color-surface-primary)"));
        assert!(css.contains("--my-card-border-color"));
        assert!(css.contains("var(--color-border)"));
    }

    #[test]
    fn generates_typescript_component() {
        let dir = temp_dir();
        generate_component(
            "my-card",
            &dir,
            GenerateOptions {
                ts: true,
                ..GenerateOptions::default()
            },
            Output::Text,
        )
        .unwrap();

        assert!(dir.join("my-card/my-card.html").is_file());
        assert!(dir.join("my-card/my-card.ts").is_file());
        assert!(!dir.join("my-card/my-card.js").exists());
    }

    #[test]
    fn generates_typescript_island_component() {
        let dir = temp_dir();
        generate_component(
            "my-card",
            &dir,
            GenerateOptions {
                island: true,
                ts: true,
                ..GenerateOptions::default()
            },
            Output::Text,
        )
        .unwrap();

        let ts = std::fs::read_to_string(dir.join("my-card/my-card.ts")).unwrap();
        assert!(ts.contains("Record<string, unknown>"));
    }

    #[test]
    fn rejects_ts_with_no_js() {
        let dir = temp_dir();
        let err = generate_component(
            "my-card",
            &dir,
            GenerateOptions {
                no_js: true,
                ts: true,
                ..GenerateOptions::default()
            },
            Output::Text,
        )
        .unwrap_err();
        assert!(err.contains("--ts cannot be used with --no-js"));
    }

    #[test]
    fn dry_run_does_not_create_files() {
        let dir = temp_dir();
        generate_component(
            "my-card",
            &dir,
            GenerateOptions {
                dry_run: true,
                ..GenerateOptions::default()
            },
            Output::Text,
        )
        .unwrap();

        assert!(!dir.join("my-card").exists());
        assert!(!dir.join("my-card.html").exists());
    }
}
