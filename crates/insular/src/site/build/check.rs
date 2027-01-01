//! Site checking orchestration and asset reference checks.

use insular_core::{Diagnostic, Template};

use super::RenderTask;

use super::Site;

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
        self.append_markdown_component_diagnostics(&mut diagnostics);

        diagnostics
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
                crate::site::pipeline::render::RenderSource::Markdown => {
                    self.check_markdown_asset_references(task, manifest, diagnostics);
                }
            }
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

        let Some(name) = self.config.layout.as_ref() else {
            return;
        };
        let layout_path = self.root.join("layouts").join(format!("{name}.html"));
        let layout_relative = self.strip_root(&layout_path);

        if let Ok(layout) = Template::parse_file_with_aliases(&layout_path, &self.config.aliases) {
            self.check_template_assets(&layout, &layout_relative, manifest, diagnostics);
        }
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
            crate::site::pipeline::render::RenderSource::Markdown => {
                self.check_markdown_page(task, diagnostics)
            }
        }
    }
}
