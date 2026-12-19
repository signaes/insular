//! HTML page checks.

use insular_core::{Diagnostic, Template};

use super::RenderTask;
use super::page::is_full_document;
use crate::site::config::PropCheck;
use crate::site::index::PageEntry;
use crate::site::props as prop_ops;

use super::Site;

fn has_orphan_named_slots(layout_name: Option<&String>, has_named_slots: bool) -> bool {
    layout_name.is_none() && has_named_slots
}

impl Site {
    pub(super) fn check_html_page(&self, task: &RenderTask, diagnostics: &mut Vec<Diagnostic>) {
        let entry = PageEntry {
            html_path: self.root.join(&task.template_path),
            sidecar: task.sidecar.clone(),
        };

        let sidecar_value = match self.parse_sidecar_layout(&task.logical_path, &entry) {
            Ok(value) => value,
            Err(err) => {
                diagnostics.push(err);
                return;
            }
        };

        let props = match self.page_props(&task.logical_path, &entry, &sidecar_value) {
            Ok(props) => props,
            Err(err) => {
                diagnostics.push(self.prop_error_diagnostic(&task.logical_path, err));
                return;
            }
        };

        let page_source = match self.read_file(&self.root.join(&task.template_path)) {
            Ok(source) => source,
            Err(err) => {
                diagnostics.push(err);
                return;
            }
        };

        let page_origin = self.root.join(&task.template_path);
        let page_analysis = match Template::parse_page_with_aliases(
            &page_source,
            &page_origin,
            &self.config.aliases,
        ) {
            Ok(analysis) => analysis,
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
            diagnostics.extend(prop_ops::check(
                &page_analysis.template,
                &props,
                &task.logical_path,
            ));
        }

        let layout_name: Option<&String> = match sidecar_value.layout.as_ref() {
            Some(Some(name)) => Some(name),
            Some(None) => None,
            None => self.config.layout.as_ref(),
        };

        if has_orphan_named_slots(layout_name, !page_analysis.named_slots.is_empty()) {
            diagnostics.push(Diagnostic::new(
                &task.logical_path,
                1,
                1,
                "page has top-level `<template slot=\"...\">` but no layout is selected",
            ));
            return;
        }

        let Some(name) = layout_name else {
            return;
        };

        if is_full_document(&page_analysis.template) {
            diagnostics.push(Diagnostic::new(
                &task.logical_path,
                1,
                1,
                "full-document pages cannot use a layout",
            ));
            return;
        }

        let layout_path = self.root.join("layouts").join(format!("{name}.html"));
        let layout_relative = self.strip_root(&layout_path);

        match Template::parse_file_with_aliases(&layout_path, &self.config.aliases) {
            Ok(layout) => {
                if self.config.prop_check == PropCheck::Strict {
                    diagnostics.extend(prop_ops::check(&layout, &props, &layout_relative));
                }
            }
            Err(err) => {
                diagnostics.push(Diagnostic::new(
                    &task.logical_path,
                    1,
                    1,
                    format!(
                        "missing layout `{}` at `{}`",
                        name,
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
