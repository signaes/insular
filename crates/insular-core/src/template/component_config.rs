//! Component-local configuration loaded from `<name>.config.json` siblings.

use std::path::{Path, PathBuf};

/// Local configuration for a single component.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ComponentConfig {
    /// CSS scoping settings.
    pub css: CssConfig,
}

/// CSS-specific configuration.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CssConfig {
    /// How this component's CSS should be scoped.
    pub scope: CssScope,
}

/// CSS scoping mode.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum CssScope {
    /// No scoping; selectors are emitted unchanged.
    #[default]
    Global,
    /// Prefix every selector with a component-specific scope class.
    Local,
}

impl CssScope {
    /// Parse a scope string from config.
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "global" => Some(CssScope::Global),
            "local" => Some(CssScope::Local),
            _ => None,
        }
    }
}

/// Load the component config next to `html_path` if it exists.
///
/// For `components/button/button.html` the config is expected at
/// `components/button/button.config.json`; for flat components it is
/// `components/button.config.json`.
pub fn load(html_path: &Path) -> ComponentConfig {
    let mut path = PathBuf::from(html_path);
    path.set_extension("config.json");
    let source = match std::fs::read_to_string(&path) {
        Ok(source) => source,
        Err(_) => return ComponentConfig::default(),
    };
    parse(&source)
}

fn parse(source: &str) -> ComponentConfig {
    let Ok(value) = crate::json::decode(source) else {
        return ComponentConfig::default();
    };
    let Value::Map(map) = value else {
        return ComponentConfig::default();
    };

    let css = map.get("css").and_then(|v| match v {
        Value::Map(css_map) => Some(css_map),
        _ => None,
    });

    let scope = css
        .and_then(|m| m.get("scope"))
        .and_then(|v| match v {
            Value::Str(s) => CssScope::parse(s),
            _ => None,
        })
        .unwrap_or_default();

    ComponentConfig {
        css: CssConfig { scope },
    }
}

use crate::Value;

/// Compute a stable, URL-safe hash of `input` using FNV-1a.
///
/// The result is returned as lowercase hex. Collisions are extremely
/// unlikely for component paths and the output is short enough to use
/// as a CSS class suffix.
pub fn fnv1a_hex(input: &str) -> String {
    const OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0000_0100_0000_01b3;

    let mut hash = OFFSET_BASIS;

    for byte in input.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(PRIME);
    }
    format!("{hash:016x}")
}

/// Build the scope class for a component from its stable identifier.
pub fn scope_class(input: &str) -> String {
    format!("insular-component-scope-{}", fnv1a_hex(input))
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)] // Tests fail fast by panicking; production paths deny both lints.
mod tests {
    use super::*;

    #[test]
    fn parses_local_scope() {
        let config = parse(r#"{"css":{"scope":"local"}}"#);
        assert_eq!(config.css.scope, CssScope::Local);
    }

    #[test]
    fn defaults_to_global() {
        let config = parse(r#"{}"#);
        assert_eq!(config.css.scope, CssScope::Global);
    }

    #[test]
    fn ignores_unknown_scope() {
        let config = parse(r#"{"css":{"scope":"outer-space"}}"#);
        assert_eq!(config.css.scope, CssScope::Global);
    }

    #[test]
    fn fnv1a_is_stable() {
        assert_eq!(fnv1a_hex("button"), fnv1a_hex("button"));
        assert_ne!(fnv1a_hex("button"), fnv1a_hex("card"));
    }

    #[test]
    fn malformed_configs_fall_back_to_defaults() {
        let cases = ["{", "[]", r#"{"css":"local"}"#, r#"{"css":{"scope":1}}"#];

        for source in cases {
            let config = parse(source);
            assert_eq!(config.css.scope, CssScope::Global, "{source}");
        }
    }

    #[test]
    fn load_without_config_returns_default() {
        let config = load(Path::new("does-not-exist/button.html"));
        assert_eq!(config, ComponentConfig::default());
    }
}
