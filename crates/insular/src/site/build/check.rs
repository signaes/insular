//! Site checking orchestration and asset reference checks.

use std::collections::BTreeSet;

use insular_core::{Diagnostic, Template};

use super::RenderTask;

use super::Site;

use crate::site::config::PropCheck;
use crate::site::props as prop_ops;

impl Site {
    /// Check the site and return any diagnostics.
    pub fn check(&self) -> Vec<Diagnostic> {
        let mut diagnostics = Vec::new();
        diagnostics.extend(self.component_sidecar_diagnostics.iter().cloned());

        let tasks = match self.collect_render_tasks() {
            Ok(tasks) => tasks,
            Err(err) => {
                diagnostics.push(err);
                return diagnostics;
            }
        };

        for task in &tasks {
            self.check_page(task, &mut diagnostics);
        }

        let components_root = self.root.join("components");
        let manifest = match crate::site::assets::AssetManifest::build(
            &self.root,
            &components_root,
            &self.index.static_files,
        ) {
            Ok(manifest) => manifest,
            Err(err) => {
                diagnostics.push(Diagnostic::new(
                    &self.root,
                    1,
                    1,
                    format!("cannot build asset manifest: {err}"),
                ));
                return diagnostics;
            }
        };

        self.check_asset_references(&tasks, &manifest, &mut diagnostics);
        self.check_css_files(&manifest, &mut diagnostics);
        self.check_tsx_components(&mut diagnostics);
        self.check_tsx_documents(&mut diagnostics);
        self.append_markdown_component_diagnostics(&mut diagnostics);

        dedupe_diagnostics(&mut diagnostics);
        diagnostics
    }

    fn check_tsx_documents(&self, diagnostics: &mut Vec<Diagnostic>) {
        let mut paths = BTreeSet::new();
        for (relative, entry) in &self.index.pages {
            if crate::runtime::paths::is_tsx_source(&entry.source_path) {
                paths.insert((relative.clone(), crate::site::tsx::DocumentKind::Page));
            }
        }
        for (relative, entry) in &self.index.dynamic_pages {
            if crate::runtime::paths::is_tsx_source(&entry.source_path) {
                paths.insert((relative.clone(), crate::site::tsx::DocumentKind::Page));
            }
        }
        for layout_path in self.index.layouts.values() {
            if crate::runtime::paths::is_tsx_source(layout_path) {
                paths.insert((
                    self.strip_root(layout_path),
                    crate::site::tsx::DocumentKind::Layout,
                ));
            }
        }
        for (relative, kind) in paths {
            let origin = self.root.join(&relative);
            let Ok(source) = self.read_file(&origin) else {
                continue;
            };
            diagnostics.extend(crate::site::tsx::typecheck_document_source(
                &source,
                &origin,
                &relative,
                Some(&self.root),
                kind,
            ));
        }
    }

    fn check_tsx_components(&self, diagnostics: &mut Vec<Diagnostic>) {
        let components_root = self.root.join("components");
        if !components_root.is_dir() {
            return;
        }
        let findings = crate::site::tsx::typecheck_components(&components_root, &self.root);
        if !findings.is_empty() {
            diagnostics.extend(findings);
            return;
        }
        if let Err(error) =
            crate::site::tsx::compile_components_in_site(&components_root, &self.root)
        {
            diagnostics.push(Diagnostic::new(&components_root, 1, 1, error.to_string()));
        }
    }

    fn check_asset_references(
        &self,
        tasks: &[RenderTask],
        manifest: &crate::site::assets::AssetManifest,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        for task in tasks {
            match task.source {
                crate::site::pipeline::render::RenderSource::Html => {
                    self.check_html_asset_references(task, manifest, diagnostics);
                }
                crate::site::pipeline::render::RenderSource::Tsx => {
                    self.check_tsx_asset_references(task, manifest, diagnostics);
                }
                crate::site::pipeline::render::RenderSource::Markdown => {
                    self.check_markdown_asset_references(task, manifest, diagnostics);
                }
            }
        }
    }

    fn check_tsx_asset_references(
        &self,
        task: &RenderTask,
        manifest: &crate::site::assets::AssetManifest,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        let origin = self.root.join(&task.template_path);
        let display = task.template_path.clone();
        let Ok(source) = self.read_file(&origin) else {
            return;
        };
        let Ok(lowered) = crate::site::tsx::lower_page(&source, &origin, &display, &self.root)
        else {
            return;
        };
        let Ok(page) =
            Template::parse_page_with_aliases(&lowered.template, &origin, &self.config.aliases)
        else {
            return;
        };
        self.check_template_assets(&page.template, &display, manifest, diagnostics);
        self.check_default_layout_assets(manifest, diagnostics);
    }

    fn check_default_layout_assets(
        &self,
        manifest: &crate::site::assets::AssetManifest,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        let Some(name) = self.config.layout.as_ref() else {
            return;
        };
        if let Some((layout, layout_relative)) = self.existing_layout_template(name) {
            self.check_template_assets(&layout, &layout_relative, manifest, diagnostics);
        }
    }

    fn check_css_files(
        &self,
        manifest: &crate::site::assets::AssetManifest,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        if !self.config.css.validate {
            return;
        }

        for relative in crate::site::css::files_to_validate(&self.config.theme, manifest) {
            let path = self.root.join(&relative);

            match self.read_file(&path) {
                Ok(source) => {
                    if let Some(diagnostic) = crate::site::css::validate_file(&relative, &source) {
                        diagnostics.push(diagnostic);
                    }
                }
                Err(err) => {
                    diagnostics.push(err);
                }
            }
        }
    }

    fn check_html_asset_references(
        &self,
        task: &RenderTask,
        manifest: &crate::site::assets::AssetManifest,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        let page_path = self.root.join(&task.template_path);
        let Ok(source) = self.read_file(&page_path) else {
            return;
        };
        let page_analysis =
            match Template::parse_page_with_aliases(&source, &page_path, &self.config.aliases) {
                Ok(analysis) => analysis,
                Err(_) => return,
            };
        self.check_template_assets(
            &page_analysis.template,
            &task.template_path,
            manifest,
            diagnostics,
        );
        self.check_default_layout_assets(manifest, diagnostics);
    }

    fn check_markdown_asset_references(
        &self,
        task: &RenderTask,
        manifest: &crate::site::assets::AssetManifest,
        diagnostics: &mut Vec<Diagnostic>,
    ) {
        let md_path = self.root.join(&task.template_path);
        let Ok(source) = self.read_file(&md_path) else {
            return;
        };
        let parsed = match crate::site::markdown::parse(&source, &md_path) {
            Ok(parsed) => parsed,
            Err(_) => return,
        };

        let sidecar_value = match self
            .parse_sidecar_layout_from_source(&task.logical_path, task.sidecar.as_deref())
        {
            Ok(value) => value,
            Err(_) => return,
        };

        let props = match self.markdown_props(&task.logical_path, &parsed, &sidecar_value) {
            Ok(props) => props,
            Err(_) => return,
        };

        let asset_functions =
            crate::site::assets::AssetFunctions::new(manifest.clone(), self.config.url_style)
                .with_json_root(&self.root);
        crate::site::markdown::rewrite_urls(&parsed.body_markdown, |url| {
            asset_functions.rewrite_markdown_url(url, &props)
        });

        for missing in asset_functions.take_missing() {
            diagnostics.push(Diagnostic::new(
                &task.template_path,
                1,
                1,
                format!("missing static asset `{missing}`"),
            ));
        }

        if let Ok(body) = crate::site::pipeline::render::analyze_content_body(
            &source,
            &parsed.body_markdown,
            &parsed,
            &md_path,
            &task.logical_path,
            &self.config.aliases,
        ) {
            self.check_template_assets(body.template(), &task.template_path, manifest, diagnostics);
        }
    }

    fn check_page(&self, task: &RenderTask, diagnostics: &mut Vec<Diagnostic>) {
        match task.source {
            crate::site::pipeline::render::RenderSource::Html => {
                self.check_html_page(task, diagnostics)
            }
            crate::site::pipeline::render::RenderSource::Tsx => {
                self.check_tsx_page(task, diagnostics)
            }
            crate::site::pipeline::render::RenderSource::Markdown => {
                self.check_markdown_page(task, diagnostics)
            }
        }
    }

    fn check_tsx_page(&self, task: &RenderTask, diagnostics: &mut Vec<Diagnostic>) {
        let origin = self.root.join(&task.template_path);
        let display = task.template_path.clone();
        let entry = crate::site::index::PageEntry {
            source_path: origin.clone(),
            sidecar: task.sidecar.clone(),
        };
        let sidecar_value = match self.parse_sidecar_layout(&task.logical_path, &entry) {
            Ok(value) => value,
            Err(err) => {
                diagnostics.push(err);
                return;
            }
        };
        let source = match self.read_file(&origin) {
            Ok(source) => source,
            Err(err) => {
                diagnostics.push(err);
                return;
            }
        };
        let lowered = match crate::site::tsx::lower_page(&source, &origin, &display, &self.root) {
            Ok(lowered) => lowered,
            Err(errors) => {
                diagnostics.extend(errors);
                return;
            }
        };
        let props = match self.page_props(
            &task.logical_path,
            &entry,
            &sidecar_value,
            &lowered.defaults,
        ) {
            Ok(props) => props,
            Err(err) => {
                diagnostics.push(self.prop_error_diagnostic(&task.logical_path, err));
                return;
            }
        };
        let page_analysis = match Template::parse_page_with_aliases(
            &lowered.template,
            &origin,
            &self.config.aliases,
        ) {
            Ok(analysis) => analysis,
            Err(err) => {
                diagnostics.extend(err.diagnostics.into_iter().map(|diagnostic| {
                    let diagnostic = self.strip_root_diagnostic(diagnostic);
                    lowered.relocate_diagnostic(&display, diagnostic)
                }));
                return;
            }
        };
        if !lowered.document && crate::site::build::is_full_document(&page_analysis.template) {
            diagnostics.push(Diagnostic::new(
                &display,
                lowered.descriptor_line,
                lowered.descriptor_column,
                "page renders a full document; set `document: true` in definePage",
            ));
            return;
        }
        if self.config.prop_check == PropCheck::Strict {
            diagnostics.extend(prop_ops::check(
                &page_analysis.template,
                &props,
                &task.logical_path,
            ));
        }
        let layout_name = match sidecar_value.layout.as_ref() {
            Some(Some(name)) => Some(name),
            Some(None) => None,
            None => self.config.layout.as_ref(),
        };
        if layout_name.is_none() && !page_analysis.named_slots.is_empty() {
            diagnostics.push(Diagnostic::new(
                &task.logical_path,
                1,
                1,
                crate::runtime::diagnostics::ORPHAN_NAMED_SLOT_MESSAGE,
            ));
            return;
        }
        let Some(name) = layout_name else {
            return;
        };
        if crate::site::build::is_full_document(&page_analysis.template) {
            diagnostics.push(Diagnostic::new(
                &task.logical_path,
                1,
                1,
                "full-document pages cannot use a layout",
            ));
            return;
        }
        let Some((layout, layout_relative)) =
            self.load_layout_template(name, &task.logical_path, diagnostics)
        else {
            return;
        };
        if self.config.prop_check == PropCheck::Strict {
            diagnostics.extend(prop_ops::check(&layout, &props, &layout_relative));
        }
    }
}

fn dedupe_diagnostics(diagnostics: &mut Vec<Diagnostic>) {
    let mut seen = BTreeSet::new();
    diagnostics.retain(|diagnostic| {
        seen.insert((
            diagnostic.path.clone(),
            diagnostic.line,
            diagnostic.column,
            diagnostic.message.clone(),
        ))
    });
}
