//! Markdown page checks.

use insular_core::{Diagnostic, Template};

use super::RenderTask;
use crate::site::config::PropCheck;
use crate::site::props as prop_ops;

use super::{SidecarValue, Site};

impl Site {
    pub(super) fn check_markdown_page(&self, task: &RenderTask, diagnostics: &mut Vec<Diagnostic>) {
        let md_path = self.root.join(&task.template_path);
        let md_source = match self.read_file(&md_path) {
            Ok(source) => source,
            Err(err) => {
                diagnostics.push(err);
                return;
            }
        };

        let parsed = match crate::site::markdown::parse(&md_source, &md_path) {
            Ok(parsed) => parsed,
            Err(err) => {
                diagnostics.push(err);
                return;
            }
        };

        let sidecar_value = match self
            .parse_sidecar_layout_from_source(&task.logical_path, task.sidecar.as_deref())
        {
            Ok(value) => value,
            Err(err) => {
                diagnostics.push(err);
                return;
            }
        };

        let props = match self.markdown_props(&task.logical_path, &parsed, &sidecar_value) {
            Ok(props) => props,
            Err(err) => {
                diagnostics.push(self.prop_error_diagnostic(&task.logical_path, err));
                return;
            }
        };

        let body = match crate::site::markdown::parse_body(
            &parsed.body_markdown,
            parsed.body_line_offset,
            parsed.body_column_offset,
            &md_path,
            &task.logical_path,
            &self.config.aliases,
        ) {
            Ok(body) => body,
            Err(err) => {
                diagnostics.extend(
                    err.diagnostics
                        .into_iter()
                        .map(|d| self.strip_root_diagnostic(d)),
                );
                return;
            }
        };

        if self.config.prop_check == PropCheck::Strict {
            for diagnostic in prop_ops::check(body.template(), &props, &task.logical_path) {
                diagnostics.push(body.relocate_prop_diagnostic(diagnostic));
            }
        }

        if let Ok(layout_name) = crate::site::pipeline::render::select_markdown_layout(
            &parsed,
            &sidecar_value,
            self.config.layout.as_ref(),
            &md_path,
        ) && layout_name.is_none()
            && !body.named_slot_names().is_empty()
        {
            diagnostics.push(Diagnostic::new(
                &task.logical_path,
                1,
                1,
                "page has top-level `<template slot=\"...\">` but no layout is selected",
            ));
        }

        if let Some(layout_name) =
            self.strict_markdown_layout_name(&parsed, &sidecar_value, &md_path)
        {
            let layout_path = self
                .root
                .join("layouts")
                .join(format!("{layout_name}.html"));
            let layout_relative = self.strip_root(&layout_path);

            match Template::parse_file_with_aliases(&layout_path, &self.config.aliases) {
                Ok(layout) => {
                    diagnostics.extend(prop_ops::check(&layout, &props, &layout_relative));
                }
                Err(err) => {
                    diagnostics.push(Diagnostic::new(
                        &task.logical_path,
                        1,
                        1,
                        format!(
                            "missing layout `{}` at `{}`",
                            layout_name,
                            layout_relative.display()
                        ),
                    ));
                    diagnostics.extend(
                        err.diagnostics
                            .into_iter()
                            .map(|d| self.strip_root_diagnostic(d)),
                    );
                }
            }
        }
    }

    fn strict_markdown_layout_name(
        &self,
        parsed: &crate::site::markdown::ParsedMarkdown,
        sidecar_value: &SidecarValue,
        md_path: &std::path::Path,
    ) -> Option<String> {
        if self.config.prop_check != PropCheck::Strict {
            return None;
        }

        crate::site::pipeline::render::select_markdown_layout(
            parsed,
            sidecar_value,
            self.config.layout.as_ref(),
            md_path,
        )
        .ok()
        .flatten()
    }
}
