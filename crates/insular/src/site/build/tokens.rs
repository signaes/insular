//! Design token stylesheet planning and writing.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use insular_core::Diagnostic;

use super::output::insert_output_path;
use super::{Site, SiteError};

pub(super) struct TokensPlan {
    pub(super) path: Option<PathBuf>,
    pub(super) content: Option<String>,
}

pub(super) fn plan_tokens(
    site: &Site,
    out: &Path,
    output_paths: &mut BTreeSet<PathBuf>,
    theme_links: &mut String,
    diagnostics: &mut Vec<Diagnostic>,
) -> TokensPlan {
    let mut tokens_path: Option<PathBuf> = None;
    let mut tokens_content: Option<String> = None;

    let design_path = site
        .config
        .design
        .system
        .clone()
        .unwrap_or_else(|| site.root.join("DESIGN.md"));
    let design_css = match crate::site::design::DesignSystem::load(&design_path) {
        Ok(Some(design)) => Some(design.to_css()),
        Ok(None) => None,
        Err(err) => {
            diagnostics.push(Diagnostic::new(
                site.strip_root(&design_path),
                1,
                1,
                format!("cannot load design system: {err}"),
            ));
            None
        }
    };

    let mut token_parts: Vec<String> = Vec::new();

    if !site.config.css.tokens.is_empty() {
        token_parts.push(crate::site::css::generate_tokens_css(
            &site.config.css.tokens,
        ));
    }

    if let Some(css) = design_css {
        token_parts.push(css);
    }

    if !token_parts.is_empty() {
        let content = token_parts.join("\n\n");
        let dst = out.join("insular-tokens.css");

        match insert_output_path(output_paths, &dst) {
            true => {
                theme_links.insert_str(
                    0,
                    "<link rel=\"stylesheet\" href=\"/insular-tokens.css\">\n",
                );
                tokens_path = Some(dst);
                tokens_content = Some(content);
            }
            false => {
                diagnostics.push(Diagnostic::new(
                    Path::new("insular.json"),
                    1,
                    1,
                    format!("output collision at `{}`", dst.display()),
                ));
            }
        }
    }

    TokensPlan {
        path: tokens_path,
        content: tokens_content,
    }
}

pub(super) fn write_tokens(tokens: &TokensPlan) -> Result<(), SiteError> {
    if let (Some(dst), Some(content)) = (&tokens.path, &tokens.content) {
        std::fs::write(dst, content)
            .map_err(|err| SiteError::Io(format!("cannot write tokens CSS: {err}")))?;
    }

    Ok(())
}
