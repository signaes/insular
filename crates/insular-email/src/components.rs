//! Built-in email components.
//!
//! Components are authored as normal insular `.html` templates with inline
//! styles. They are written to a temporary directory on `EmailTemplate::load`
//! so the analyzer can resolve them through global aliases.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::error::EmailError;

/// Built-in email component definitions.
///
/// Each tuple is `(tag_name, template_source)`. Sources reference named
/// design tokens as `[[token:name]]`; [`BuiltinDir::create`] resolves them
/// from the token table before writing the temporary component files.
pub const BUILTINS: &[(&str, &str)] = &[
    (
        "email-container",
        r#"<table role="presentation" cellspacing="0" cellpadding="0" border="0" width="100%" style="border-collapse: collapse; mso-table-lspace: [[token:outlook.table-offset]]; mso-table-rspace: [[token:outlook.table-offset]];">
  <tr>
    <td align="{{ align ?? 'center' }}" valign="{{ valign ?? 'top' }}" style="padding: {{ padding ?? '[[token:space.none]]' }};">
      <slot></slot>
    </td>
  </tr>
</table>"#,
    ),
    (
        "email-section",
        r#"<table role="presentation" cellspacing="0" cellpadding="0" border="0" width="{{ width ?? '[[token:layout.content-width]]' }}" style="border-collapse: collapse; mso-table-lspace: [[token:outlook.table-offset]]; mso-table-rspace: [[token:outlook.table-offset]]; width: {{ width ?? '[[token:layout.content-width]]' }}px; max-width: 100%;">
  <tr>
    <td style="padding: {{ padding ?? '[[token:space.lg]]' }}; background-color: {{ bg ?? '[[token:color.surface]]' }};">
      <slot></slot>
    </td>
  </tr>
</table>"#,
    ),
    (
        "email-row",
        r#"<table role="presentation" cellspacing="0" cellpadding="0" border="0" width="100%" style="border-collapse: collapse; mso-table-lspace: [[token:outlook.table-offset]]; mso-table-rspace: [[token:outlook.table-offset]];">
  <tr>
    <slot></slot>
  </tr>
</table>"#,
    ),
    (
        "email-column",
        r#"<td width="{{ width ?? '[[token:layout.column-width]]' }}" valign="{{ valign ?? 'top' }}" style="width: {{ width ?? '[[token:layout.column-width]]' }};">
  <slot></slot>
</td>"#,
    ),
    (
        "email-text",
        r#"<p style="margin: [[token:space.none]] [[token:space.none]] {{ margin_bottom ?? '[[token:space.md]]' }} [[token:space.none]]; font-family: {{ font_family ?? '[[token:font.family.sans]]' }}; font-size: {{ font_size ?? '[[token:font.size.body]]' }}; line-height: {{ line_height ?? '[[token:line-height.body]]' }}; color: {{ color ?? '[[token:color.text]]' }};">
  <slot></slot>
</p>"#,
    ),
    (
        "email-button",
        r#"<table role="presentation" cellspacing="0" cellpadding="0" border="0" style="border-collapse: separate; width: auto;">
  <tr>
    <td align="center" bgcolor="{{ bg ?? '[[token:color.action.background]]' }}" style="border-radius: {{ radius ?? '[[token:radius.sm]]' }};">
      <a href="{{ href }}" style="display: inline-block; padding: {{ py ?? '[[token:space.sm]]' }} {{ px ?? '[[token:space.xl]]' }}; color: {{ color ?? '[[token:color.action.text]]' }}; text-decoration: none; border-radius: {{ radius ?? '[[token:radius.sm]]' }};">
        <slot></slot>
      </a>
    </td>
  </tr>
</table>"#,
    ),
    (
        "email-image",
        r#"<img src="{{ src }}" alt="{{ alt ?? '' }}" width="{{ width ?? '' }}" height="{{ height ?? '' }}" style="display: block; max-width: 100%;" />"#,
    ),
    (
        "email-link",
        r#"<a href="{{ href }}" style="color: {{ color ?? '[[token:color.link]]' }}; text-decoration: underline;">
  <slot></slot>
</a>"#,
    ),
    (
        "email-divider",
        r#"<table role="presentation" cellspacing="0" cellpadding="0" border="0" width="100%" style="border-collapse: collapse;">
  <tr>
    <td style="padding: {{ py ?? '[[token:space.md]]' }} [[token:space.none]]; border-top: {{ height ?? '[[token:border.thin]]' }} solid {{ color ?? '[[token:color.divider]]' }};"></td>
  </tr>
</table>"#,
    ),
];

/// A temporary directory holding the built-in component files.
#[derive(Debug)]
pub struct BuiltinDir {
    path: PathBuf,
    aliases: BTreeMap<String, PathBuf>,
}

impl BuiltinDir {
    /// Write built-in components to a fresh temporary directory.
    pub fn create() -> Result<Self, EmailError> {
        let path = temp_dir()?;
        let components_dir = path.join("components");
        let aliases = write_builtins(&components_dir)?;

        Ok(Self { path, aliases })
    }

    /// Global aliases that map built-in tag names to their HTML files.
    pub fn aliases(&self) -> &BTreeMap<String, PathBuf> {
        &self.aliases
    }

    /// Path to the temporary directory root.
    pub fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for BuiltinDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

fn write_builtins(components_dir: &Path) -> Result<BTreeMap<String, PathBuf>, EmailError> {
    std::fs::create_dir_all(components_dir).map_err(|err| EmailError::Builtin {
        message: format!("cannot create components dir: {err}"),
    })?;

    let mut aliases = BTreeMap::new();

    for (tag, source) in BUILTINS {
        let file_path = write_builtin(components_dir, tag, source)?;
        aliases.insert(tag.to_string(), file_path);
    }

    Ok(aliases)
}

fn write_builtin(components_dir: &Path, tag: &str, source: &str) -> Result<PathBuf, EmailError> {
    let file_name = format!("{tag}.html");
    let file_path = components_dir.join(&file_name);
    let resolved = crate::tokens::resolve_template(source).map_err(|err| EmailError::Builtin {
        message: format!("{tag}: {err}"),
    })?;
    std::fs::write(&file_path, resolved).map_err(|err| EmailError::Builtin {
        message: format!("cannot write {file_name}: {err}"),
    })?;

    Ok(file_path)
}

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

fn temp_dir() -> Result<PathBuf, EmailError> {
    let dir = next_temp_path(&std::env::temp_dir());
    create_temp_dir(&dir)?;
    Ok(dir)
}

fn next_temp_path(base: &Path) -> PathBuf {
    let pid = std::process::id();
    let seq = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    base.join(format!("insular-email-{pid}-{seq}"))
}

fn create_temp_dir(path: &Path) -> Result<(), EmailError> {
    std::fs::create_dir_all(path).map_err(|err| EmailError::Builtin {
        message: format!("cannot create temp dir: {err}"),
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)] // Tests fail fast by panicking; production paths deny both lints.
mod tests {
    use super::*;

    #[test]
    fn creates_builtins() {
        let dir = BuiltinDir::create().unwrap();
        let path = &dir.aliases()["email-button"];
        assert!(path.is_file());
        let contents = std::fs::read_to_string(path).unwrap();
        assert!(contents.contains("<table"));
    }

    #[test]
    fn aliases_map_all_builtins() {
        let dir = BuiltinDir::create().unwrap();
        assert_eq!(dir.aliases().len(), BUILTINS.len());
        for (tag, _) in BUILTINS {
            assert!(dir.aliases().contains_key(*tag));
        }
    }

    fn contains_raw_length_literal(source: &str) -> bool {
        source.as_bytes().windows(3).any(|window| {
            window[0].is_ascii_digit()
                && window[1] == b'p'
                && (window[2] == b'x' || window[2] == b't')
        })
    }

    #[test]
    fn raw_length_literal_detection() {
        let cases: &[(&str, bool)] = &[
            ("16px", true),
            ("0pt", true),
            ("600", false),
            ("text", false),
            ("}}px", false),
        ];

        for (source, expected) in cases {
            assert_eq!(contains_raw_length_literal(source), *expected, "{source}");
        }
    }

    #[test]
    fn write_builtin_reports_resolution_error() {
        let dir = scratch_dir();

        let err = write_builtin(&dir, "email-bad", "[[token:color.missing]]").unwrap_err();
        assert!(matches!(
            err,
            EmailError::Builtin { message }
                if message.contains("email-bad: unknown email token `color.missing`")
        ));

        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn builtin_templates_contain_no_raw_style_literals() {
        for (tag, source) in BUILTINS {
            assert!(!source.contains('#'), "{tag} contains a raw hex literal");
            assert!(
                !contains_raw_length_literal(source),
                "{tag} contains a raw length literal"
            );
            assert!(
                !source.contains("Arial"),
                "{tag} contains a raw font family"
            );
            assert!(
                crate::tokens::resolve_template(source).is_ok(),
                "{tag} has an unresolved token placeholder"
            );
        }
    }

    #[test]
    fn resolved_builtins_render_token_values() {
        let dir = BuiltinDir::create().unwrap();
        let section = std::fs::read_to_string(&dir.aliases()["email-section"]).unwrap();
        assert!(section.contains(crate::tokens::COLOR_SURFACE));
        assert!(section.contains(crate::tokens::SPACE_LG));

        let button = std::fs::read_to_string(&dir.aliases()["email-button"]).unwrap();
        assert!(button.contains(crate::tokens::COLOR_ACTION_BACKGROUND));
        assert!(button.contains(crate::tokens::COLOR_ACTION_TEXT));

        let divider = std::fs::read_to_string(&dir.aliases()["email-divider"]).unwrap();
        assert!(divider.contains(crate::tokens::COLOR_DIVIDER));
    }

    fn scratch_dir() -> PathBuf {
        let dir = next_temp_path(&std::env::temp_dir());
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn write_builtins_reports_components_dir_error() {
        let dir = scratch_dir();
        let blocker = dir.join("blocker");
        std::fs::write(&blocker, "not a directory").unwrap();

        let err = write_builtins(&blocker).unwrap_err();
        assert!(matches!(
            err,
            EmailError::Builtin { message } if message.contains("cannot create components dir")
        ));

        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn write_builtins_reports_write_error() {
        let dir = scratch_dir();
        std::fs::create_dir(dir.join("email-container.html")).unwrap();

        let err = write_builtins(&dir).unwrap_err();
        assert!(matches!(
            err,
            EmailError::Builtin { message } if message.contains("cannot write email-container.html")
        ));

        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn next_temp_path_is_unique_and_under_base() {
        let base = Path::new("/tmp/base");
        let first = next_temp_path(base);
        let second = next_temp_path(base);
        assert_ne!(first, second);
        assert!(first.starts_with(base));
        assert!(second.starts_with(base));
    }

    #[test]
    fn create_temp_dir_reports_error() {
        let dir = scratch_dir();
        let blocker = dir.join("blocker");
        std::fs::write(&blocker, "not a directory").unwrap();

        let err = create_temp_dir(&blocker).unwrap_err();
        assert!(matches!(
            err,
            EmailError::Builtin { message } if message.contains("cannot create temp dir")
        ));

        std::fs::remove_dir_all(&dir).unwrap();
    }
}
