//! The `insular new` command.

use std::path::Path;
use std::process::ExitCode;

use serde::Serialize;

use crate::output::Output;

/// Structured output for `insular new`.
#[derive(Serialize)]
struct NewResult {
    /// Always `true` for a successful creation.
    ok: bool,

    /// Absolute or relative path to the created site.
    dir: String,
}

const INSULAR_JSON: &str = r#"{
  "site": { "title": "New Insular Site" },
  "layout": "base",
  "url_style": "pretty",
  "prop_check": "strict"
}
"#;

const PAGE_INDEX_JSON: &str = r#"{
  "title": "Home"
}
"#;

const PAGE_INDEX_HTML: &str = "<h1>{{ title }}</h1>\n<p>Welcome to your new Insular site.</p>\n";

const LAYOUT_BASE_HTML: &str = r#"<!DOCTYPE html>
<html lang="en">
  <head>
    <meta charset="utf-8">
    <title>{{ title }} · {{ site.title }}</title>
    <link rel="stylesheet" href="/style.css">
  </head>
  <body>
    <slot></slot>
  </body>
</html>
"#;

const COMPONENT_GREETING_HTML: &str = "<p>Hello from a component!</p>\n";

const STATIC_STYLE_CSS: &str = "body { font-family: system-ui, sans-serif; }\n";

const GITIGNORE: &str = "dist/\n";

const README_MD: &str = "# New Insular Site\n\n- Build: `insular build`\n- Check: `insular check`\n- Dev server: `insular dev`\n";

/// Run `insular new <dir>`.
pub fn run(dir: &Path, out: Output) -> ExitCode {
    if dir.exists() {
        out.error(&format!("directory `{}` already exists", dir.display()));
        return ExitCode::FAILURE;
    }

    if let Err(err) = create_scaffold(dir) {
        out.error(&format!("cannot create site: {err}"));
        return ExitCode::FAILURE;
    }

    let dir_string = dir.display().to_string();
    out.print(
        &format!("Created new Insular site in `{}`", dir.display()),
        &NewResult {
            ok: true,
            dir: dir_string,
        },
    );
    ExitCode::SUCCESS
}

fn create_scaffold(dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;

    write_file(dir, "insular.json", INSULAR_JSON)?;
    write_file(dir, "pages/index.json", PAGE_INDEX_JSON)?;
    write_file(dir, "pages/index.html", PAGE_INDEX_HTML)?;
    write_file(dir, "layouts/base.html", LAYOUT_BASE_HTML)?;
    write_file(dir, "components/greeting.html", COMPONENT_GREETING_HTML)?;
    write_file(dir, "static/style.css", STATIC_STYLE_CSS)?;
    write_file(dir, ".gitignore", GITIGNORE)?;
    write_file(dir, "README.md", README_MD)?;
    std::fs::create_dir_all(dir.join("content"))?;

    Ok(())
}

fn write_file(dir: &Path, name: &str, content: &str) -> std::io::Result<()> {
    let path = dir.join(name);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, content)
}
