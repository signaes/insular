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
/// Each tuple is `(tag_name, template_source)`.
pub const BUILTINS: &[(&str, &str)] = &[
    (
        "email-container",
        r#"<table role="presentation" cellspacing="0" cellpadding="0" border="0" width="100%" style="border-collapse: collapse; mso-table-lspace: 0pt; mso-table-rspace: 0pt;">
  <tr>
    <td align="{{ align ?? 'center' }}" valign="{{ valign ?? 'top' }}" style="padding: {{ padding ?? '0' }};">
      <slot></slot>
    </td>
  </tr>
</table>"#,
    ),
    (
        "email-section",
        r#"<table role="presentation" cellspacing="0" cellpadding="0" border="0" width="{{ width ?? '600' }}" style="border-collapse: collapse; mso-table-lspace: 0pt; mso-table-rspace: 0pt; width: {{ width ?? '600' }}px; max-width: 100%;">
  <tr>
    <td style="padding: {{ padding ?? '20px' }}; background-color: {{ bg ?? '#ffffff' }};">
      <slot></slot>
    </td>
  </tr>
</table>"#,
    ),
    (
        "email-row",
        r#"<table role="presentation" cellspacing="0" cellpadding="0" border="0" width="100%" style="border-collapse: collapse; mso-table-lspace: 0pt; mso-table-rspace: 0pt;">
  <tr>
    <slot></slot>
  </tr>
</table>"#,
    ),
    (
        "email-column",
        r#"<td width="{{ width ?? '50%' }}" valign="{{ valign ?? 'top' }}" style="width: {{ width ?? '50%' }};">
  <slot></slot>
</td>"#,
    ),
    (
        "email-text",
        r#"<p style="margin: 0 0 {{ margin_bottom ?? '16px' }} 0; font-family: {{ font_family ?? 'Arial, sans-serif' }}; font-size: {{ font_size ?? '16px' }}; line-height: {{ line_height ?? '1.5' }}; color: {{ color ?? '#333333' }};">
  <slot></slot>
</p>"#,
    ),
    (
        "email-button",
        r#"<table role="presentation" cellspacing="0" cellpadding="0" border="0" style="border-collapse: separate; width: auto;">
  <tr>
    <td align="center" bgcolor="{{ bg ?? '#000000' }}" style="border-radius: {{ radius ?? '4px' }};">
      <a href="{{ href }}" style="display: inline-block; padding: {{ py ?? '12px' }} {{ px ?? '24px' }}; color: {{ color ?? '#ffffff' }}; text-decoration: none; border-radius: {{ radius ?? '4px' }};">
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
        r#"<a href="{{ href }}" style="color: {{ color ?? '#0066cc' }}; text-decoration: underline;">
  <slot></slot>
</a>"#,
    ),
    (
        "email-divider",
        r#"<table role="presentation" cellspacing="0" cellpadding="0" border="0" width="100%" style="border-collapse: collapse;">
  <tr>
    <td style="padding: {{ py ?? '16px' }} 0; border-top: {{ height ?? '1px' }} solid {{ color ?? '#dddddd' }};"></td>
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
        let file_name = format!("{tag}.html");
        let file_path = components_dir.join(&file_name);
        std::fs::write(&file_path, source).map_err(|err| EmailError::Builtin {
            message: format!("cannot write {file_name}: {err}"),
        })?;
        aliases.insert(tag.to_string(), file_path);
    }

    Ok(aliases)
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
