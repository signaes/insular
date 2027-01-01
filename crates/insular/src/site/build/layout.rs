//! Layout lookup and template loading for HTML and TSX layouts.

use std::path::{Path, PathBuf};

use insular_core::{Diagnostic, Template};

use super::Site;

impl Site {
    /// Expected HTML layout path used in missing-layout diagnostics.
    pub(crate) fn expected_layout_path(&self, name: &str) -> PathBuf {
        self.root.join("layouts").join(format!("{name}.html"))
    }

    /// Load a selected layout template, recording missing or parse errors.
    pub(crate) fn load_layout_template(
        &self,
        name: &str,
        logical_path: &Path,
        diagnostics: &mut Vec<Diagnostic>,
    ) -> Option<(Template, PathBuf)> {
        let Some(layout_path) = self.index.layouts.get(name).cloned() else {
            let expected = self.expected_layout_path(name);
            diagnostics.push(Diagnostic::new(
                logical_path,
                1,
                1,
                format!(
                    "missing layout `{name}` at `{}`",
                    self.strip_root(&expected).display()
                ),
            ));
            return None;
        };
        let relative = self.strip_root(&layout_path);
        match self.parse_layout(&layout_path, &relative) {
            Ok(template) => Some((template, relative)),
            Err(mut errors) => {
                diagnostics.push(Diagnostic::new(
                    logical_path,
                    1,
                    1,
                    format!("missing layout `{name}` at `{}`", relative.display()),
                ));
                diagnostics.append(&mut errors);
                None
            }
        }
    }

    /// Load a layout template for asset scanning without emitting diagnostics.
    pub(crate) fn existing_layout_template(&self, name: &str) -> Option<(Template, PathBuf)> {
        let layout_path = self.index.layouts.get(name)?.clone();
        let relative = self.strip_root(&layout_path);
        self.parse_layout(&layout_path, &relative)
            .ok()
            .map(|template| (template, relative))
    }

    fn parse_layout(
        &self,
        layout_path: &Path,
        relative: &Path,
    ) -> Result<Template, Vec<Diagnostic>> {
        if crate::runtime::paths::is_tsx_source(layout_path) {
            let source = self.read_file(layout_path).map_err(|error| vec![error])?;
            let lowered =
                crate::site::tsx::lower_layout(&source, layout_path, relative, &self.root)?;
            Template::parse_with_aliases(&lowered.template, layout_path, &self.config.aliases)
                .map_err(|error| {
                    error
                        .diagnostics
                        .into_iter()
                        .map(|mut diagnostic| {
                            diagnostic = self.strip_root_diagnostic(diagnostic);
                            if diagnostic.path == relative {
                                diagnostic.line = lowered.descriptor_line;
                                diagnostic.column = lowered.descriptor_column;
                            }
                            diagnostic
                        })
                        .collect()
                })
        } else {
            Template::parse_file_with_aliases(layout_path, &self.config.aliases).map_err(|error| {
                error
                    .diagnostics
                    .into_iter()
                    .map(|diagnostic| self.strip_root_diagnostic(diagnostic))
                    .collect()
            })
        }
    }
}
