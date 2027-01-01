use super::*;

use insular_core::template::motion::MotionStyleMode;

/// Site-level configuration.
#[derive(Debug, Clone, PartialEq)]
pub struct SiteConfig {
    /// Output directory, relative to the site root.
    pub out: PathBuf,

    /// Default layout name, if any.
    pub layout: Option<String>,

    /// URL mapping style.
    pub url_style: UrlStyle,

    /// Page prop validation mode.
    pub prop_check: PropCheck,

    /// `site` prop injected on every page.
    pub site: Value,

    /// Global component aliases declared in `insular.json`.
    ///
    /// Keys are tag names; values are unresolved component paths relative to
    /// the site root. `load()` resolves these to absolute paths before storing
    /// them in the returned config.
    pub aliases: Aliases,

    /// Site theme CSS files declared in `insular.json`.
    ///
    /// Each path is resolved to an absolute path relative to the site root by
    /// `load()`. The files are linked into every rendered page in the order
    /// declared.
    pub theme: Vec<PathBuf>,

    /// Whether to emit a `.md` companion file for every rendered page.
    pub markdown_output: bool,

    /// Image processing configuration.
    pub images: ImageConfig,

    /// CSS processing configuration.
    pub css: CssConfig,

    /// Design-system configuration.
    pub design: DesignConfig,

    /// Motion component style delivery configuration.
    pub motion: MotionConfig,
}

/// Configuration for the `assets/images/` processing pipeline.
#[derive(Debug, Clone, PartialEq)]
pub struct ImageConfig {
    /// Target widths in pixels for generated variants.
    pub widths: Vec<u32>,

    /// Additional output formats to generate besides the default fallback.
    ///
    /// Supported values: `"webp"`, `"avif"`.
    pub formats: Vec<String>,
}

impl Default for ImageConfig {
    fn default() -> Self {
        Self {
            widths: vec![640, 1024, 1600],
            formats: Vec::new(),
        }
    }
}

/// CSS processing configuration.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct CssConfig {
    /// When true, `insular check` validates every CSS file the build
    /// touches (theme files and component CSS siblings) and reports
    /// syntax errors as diagnostics.
    pub validate: bool,

    /// Design tokens to expose as CSS custom properties.
    ///
    /// Each key becomes `--<key>` inside a generated `:root` block.
    pub tokens: BTreeMap<String, String>,
}

/// Configuration for declarative motion style delivery.
#[derive(Debug, Clone, PartialEq)]
pub struct MotionConfig {
    /// How initial motion declarations are delivered to the browser.
    pub styles: MotionStyleMode,
}

impl Default for MotionConfig {
    fn default() -> Self {
        Self {
            styles: MotionStyleMode::Stylesheet,
        }
    }
}

/// Design-system configuration.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct DesignConfig {
    /// Path to a single `DESIGN.md` file.
    ///
    /// If `None`, the build looks for `DESIGN.md` at the site root.
    /// If the file does not exist, no tokens are generated from DESIGN.md.
    pub system: Option<PathBuf>,
}

impl Default for SiteConfig {
    fn default() -> Self {
        Self {
            out: PathBuf::from("dist"),
            layout: None,
            url_style: UrlStyle::Pretty,
            prop_check: PropCheck::Strict,
            site: Value::Map(BTreeMap::new()),
            aliases: Aliases::new(),
            theme: Vec::new(),
            markdown_output: false,
            images: ImageConfig::default(),
            css: CssConfig::default(),
            design: DesignConfig::default(),
            motion: MotionConfig::default(),
        }
    }
}

/// URL mapping style.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UrlStyle {
    /// `pages/about.html` → `dist/about/index.html`.
    Pretty,

    /// `pages/about.html` → `dist/about.html`.
    File,
}

/// Page prop validation mode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PropCheck {
    /// Report a diagnostic for every missing page prop.
    Strict,

    /// Silently render missing props as `Null`.
    Lenient,
}
