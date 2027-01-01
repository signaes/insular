//! Layout template loading for `ViewEngine` HTML and TSX layouts.

use std::path::Path;

use insular_core::{Diagnostic, Template};

use super::{ViewEngine, ViewEngineError};

impl ViewEngine {
    pub(super) fn layout_template(
        &self,
        logical_path: &Path,
        name: &str,
    ) -> Result<Template, ViewEngineError> {
        let Some(layout_path) = self.layouts.get(name).cloned() else {
            let expected = self.root.join("layouts").join(format!("{name}.html"));
            return Err(ViewEngineError::Diagnostics(vec![Diagnostic::new(
                logical_path,
                1,
                1,
                format!("missing layout `{name}` at `{}`", expected.display()),
            )]));
        };

        if crate::runtime::paths::is_tsx_source(&layout_path) {
            return self.tsx_layout_template(logical_path, name, &layout_path);
        }

        match Template::parse_file_with_aliases(&layout_path, &self.config.aliases) {
            Ok(layout) => Ok(layout),
            Err(err) => {
                let mut diagnostics = vec![Diagnostic::new(
                    logical_path,
                    1,
                    1,
                    format!("missing layout `{name}` at `{}`", layout_path.display()),
                )];
                diagnostics.extend(err.diagnostics);
                Err(ViewEngineError::Diagnostics(diagnostics))
            }
        }
    }

    #[cfg(feature = "site")]
    fn tsx_layout_template(
        &self,
        _logical_path: &Path,
        name: &str,
        layout_path: &Path,
    ) -> Result<Template, ViewEngineError> {
        let relative = layout_path.strip_prefix(&self.root).unwrap_or(layout_path);
        let source = std::fs::read_to_string(layout_path).map_err(|err| {
            ViewEngineError::Diagnostics(vec![Diagnostic::new(
                relative,
                1,
                1,
                format!("cannot read layout `{name}`: {err}"),
            )])
        })?;
        let lowered = crate::site::tsx::lower_layout(&source, layout_path, relative, &self.root)
            .map_err(ViewEngineError::Diagnostics)?;
        match Template::parse_with_aliases(&lowered.template, layout_path, &self.config.aliases) {
            Ok(layout) => Ok(layout),
            Err(err) => {
                let diagnostics = err
                    .diagnostics
                    .into_iter()
                    .map(|mut diagnostic| {
                        if diagnostic.path == layout_path {
                            diagnostic.path = relative.to_path_buf();
                            diagnostic.line = lowered.descriptor_line;
                            diagnostic.column = lowered.descriptor_column;
                        }
                        diagnostic
                    })
                    .collect();
                Err(ViewEngineError::Diagnostics(diagnostics))
            }
        }
    }

    #[cfg(not(feature = "site"))]
    fn tsx_layout_template(
        &self,
        logical_path: &Path,
        _name: &str,
        _layout_path: &Path,
    ) -> Result<Template, ViewEngineError> {
        Err(ViewEngineError::Diagnostics(vec![Diagnostic::new(
            logical_path,
            1,
            1,
            "TSX layouts require the `site` feature",
        )]))
    }
}
