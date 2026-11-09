//! Built-in email components.
//!
//! Components are authored as normal insular `.html` templates with inline
//! styles. They are written to a temporary directory on `EmailTemplate::load`
//! so the analyzer can resolve them through global aliases.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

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
        std::fs::create_dir_all(&components_dir).map_err(|err| EmailError::Builtin {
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

fn temp_dir() -> Result<PathBuf, EmailError> {
    let pid = std::process::id();
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|err| EmailError::Builtin {
            message: format!("system time error: {err}"),
        })?
        .as_nanos();

    let dir = std::env::temp_dir().join(format!("insular-email-{pid}-{nanos}"));
    std::fs::create_dir_all(&dir).map_err(|err| EmailError::Builtin {
        message: format!("cannot create temp dir: {err}"),
    })?;
    Ok(dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_builtins() {
        let dir = BuiltinDir::create().unwrap();
        let path = dir.path().join("components/email-button.html");
        assert!(path.is_file());
        let contents = std::fs::read_to_string(&path).unwrap();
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
}
