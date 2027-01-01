//! Page rendering pipeline.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use insular_core::template::ast::ComponentDef;
use insular_core::{Diagnostic, Slots, Template, Value};

use crate::site::component_assets;
use crate::site::config::PropCheck;
use crate::site::index::PageEntry;
use crate::site::markdown::{self, ParsedMarkdown};
use crate::site::props as prop_ops;

mod content_body;
mod helpers;
mod html;
mod markdown_page;
mod tsx_page;
pub(crate) use self::content_body::analyze_content_body;
pub(crate) use self::markdown_page::select_markdown_layout;

/// Source type for a render task.
#[derive(Debug, Clone, PartialEq)]
pub enum RenderSource {
    /// A `.html` page or dynamic route template.
    Html,

    /// A `.tsx` page or dynamic route template.
    Tsx,

    /// A `.md` or `.mdx` content page; the template path points to the source.
    Markdown,
}

/// A concrete page to render, produced from either a static page, a dynamic
/// route sidecar entry, or a markdown content page.
pub struct RenderTask {
    /// Logical path used for `page.url`, `page.path`, and output path
    /// computation. For dynamic routes this has parameter placeholders
    /// replaced with actual values.
    pub logical_path: PathBuf,

    /// Source path to the template. For HTML pages this is the `.html` file;
    /// for dynamic routes it is the `[param].html` template; for markdown it
    /// is the `.md` source file.
    pub template_path: PathBuf,

    /// Synthetic sidecar object for this render, or `None` for a page without
    /// a sidecar.
    pub sidecar: Option<String>,

    /// Whether the source is HTML or Markdown.
    pub source: RenderSource,
}

/// A rendered page ready for asset injection and writing.
pub struct RenderedPage {
    /// Output path relative to the build output directory.
    pub output_path: PathBuf,

    /// Final HTML string (before asset injection).
    pub html: String,

    /// Rendered `mrk::Node` tree used for island and salt discovery.
    pub nodes: Vec<mrk::Node>,

    /// Island component definitions referenced by this page.
    pub island_defs: BTreeMap<String, Rc<ComponentDef>>,

    /// Regular component definitions referenced by this page.
    pub regular_defs: BTreeMap<String, Rc<ComponentDef>>,

    /// Original markdown body for `.md` sources, or a best-effort markdown
    /// rendering for `.html` sources. Only set when `markdown_output` is true.
    pub markdown_body: Option<String>,
}

/// Render every task into a page output and collect diagnostics.
pub fn render_pages(
    site: &crate::site::Site,
    tasks: &[RenderTask],
    asset_functions: &crate::site::assets::AssetFunctions,
) -> (Vec<RenderedPage>, Vec<Diagnostic>) {
    let ctx = insular_core::template::render::Context {
        functions: asset_functions,
        motion_styles: site.config().motion.styles,
    };

    let mut pages = Vec::with_capacity(tasks.len());
    let mut diagnostics = Vec::new();

    for task in tasks {
        asset_functions.clear_missing();

        let (page, mut page_diagnostics) = match task.source {
            RenderSource::Html => html::render_html_page(site, task, &ctx, asset_functions),
            RenderSource::Tsx => tsx_page::render_tsx_page(site, task, &ctx, asset_functions),
            RenderSource::Markdown => {
                markdown_page::render_markdown_page(site, task, &ctx, asset_functions)
            }
        };

        diagnostics.append(&mut page_diagnostics);

        if let Some(page) = page {
            pages.push(page);
        }
    }

    (pages, diagnostics)
}
