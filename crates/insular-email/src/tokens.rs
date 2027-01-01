//! Named design tokens for built-in email components.
//!
//! Email clients do not reliably support CSS custom properties or `oklch()`,
//! so built-in components emit concrete values in inline `style` attributes
//! (the documented CSS-05 exception in `PLAN.md` §11). Raw color and length
//! values live only in this table; built-in template sources reference tokens
//! as `[[token:name]]` and [`resolve_template`] substitutes them before the
//! analyzer reads the template.

/// Surface color for email bodies, sections, and filled-button text.
pub(crate) const COLOR_SURFACE: &str = "#ffffff";
/// Default body text color.
pub(crate) const COLOR_TEXT: &str = "#333333";
/// Filled button background color.
pub(crate) const COLOR_ACTION_BACKGROUND: &str = "#000000";
/// Filled button text color.
pub(crate) const COLOR_ACTION_TEXT: &str = "#ffffff";
/// Default link color.
pub(crate) const COLOR_LINK: &str = "#0066cc";
/// Divider border color, dark enough for 3:1 contrast on the surface.
pub(crate) const COLOR_DIVIDER: &str = "#8c8c8c";

/// No spacing.
pub(crate) const SPACE_NONE: &str = "0";
/// Small spacing (button vertical padding).
pub(crate) const SPACE_SM: &str = "12px";
/// Medium spacing (text margin and divider padding).
pub(crate) const SPACE_MD: &str = "16px";
/// Large spacing (section padding).
pub(crate) const SPACE_LG: &str = "20px";
/// Extra-large spacing (button horizontal padding).
pub(crate) const SPACE_XL: &str = "24px";

/// Small corner radius.
pub(crate) const RADIUS_SM: &str = "4px";
/// Thin border width.
pub(crate) const BORDER_THIN: &str = "1px";
/// Default section content width in pixels.
pub(crate) const LAYOUT_CONTENT_WIDTH: &str = "600";
/// Default column width inside a row.
pub(crate) const LAYOUT_COLUMN_WIDTH: &str = "50%";
/// Outlook table spacing reset.
pub(crate) const OUTLOOK_TABLE_OFFSET: &str = "0pt";

/// Sans-serif font stack used by email clients.
pub(crate) const FONT_FAMILY_SANS: &str = "Arial, sans-serif";
/// Default body font size.
pub(crate) const FONT_SIZE_BODY: &str = "16px";
/// Default body line height.
pub(crate) const LINE_HEIGHT_BODY: &str = "1.5";

/// Named token table shared by template resolution and tests.
pub(crate) const TOKENS: &[(&str, &str)] = &[
    ("color.surface", COLOR_SURFACE),
    ("color.text", COLOR_TEXT),
    ("color.action.background", COLOR_ACTION_BACKGROUND),
    ("color.action.text", COLOR_ACTION_TEXT),
    ("color.link", COLOR_LINK),
    ("color.divider", COLOR_DIVIDER),
    ("space.none", SPACE_NONE),
    ("space.sm", SPACE_SM),
    ("space.md", SPACE_MD),
    ("space.lg", SPACE_LG),
    ("space.xl", SPACE_XL),
    ("radius.sm", RADIUS_SM),
    ("border.thin", BORDER_THIN),
    ("layout.content-width", LAYOUT_CONTENT_WIDTH),
    ("layout.column-width", LAYOUT_COLUMN_WIDTH),
    ("outlook.table-offset", OUTLOOK_TABLE_OFFSET),
    ("font.family.sans", FONT_FAMILY_SANS),
    ("font.size.body", FONT_SIZE_BODY),
    ("line-height.body", LINE_HEIGHT_BODY),
];

const PLACEHOLDER_OPEN: &str = "[[token:";
const PLACEHOLDER_CLOSE: &str = "]]";

/// Errors reported while substituting token placeholders in a template.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum TokenError {
    /// A placeholder named a token that is not in the table.
    Unknown(String),
    /// A placeholder was opened without a closing delimiter.
    Unterminated,
}

impl std::fmt::Display for TokenError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            TokenError::Unknown(name) => write!(formatter, "unknown email token `{name}`"),
            TokenError::Unterminated => write!(formatter, "unterminated token placeholder"),
        }
    }
}

/// Substitute every `[[token:name]]` placeholder with its table value.
pub(crate) fn resolve_template(source: &str) -> Result<String, TokenError> {
    let mut output = String::with_capacity(source.len());
    let mut rest = source;

    while let Some(start) = rest.find(PLACEHOLDER_OPEN) {
        output.push_str(&rest[..start]);
        let after_open = &rest[start + PLACEHOLDER_OPEN.len()..];
        let Some(end) = after_open.find(PLACEHOLDER_CLOSE) else {
            return Err(TokenError::Unterminated);
        };

        let name = &after_open[..end];
        let Some(value) = lookup(name) else {
            return Err(TokenError::Unknown(name.to_string()));
        };

        output.push_str(value);
        rest = &after_open[end + PLACEHOLDER_CLOSE.len()..];
    }

    output.push_str(rest);

    Ok(output)
}

fn lookup(name: &str) -> Option<&'static str> {
    TOKENS
        .iter()
        .find(|(token, _)| *token == name)
        .map(|(_, value)| *value)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)] // Tests fail fast by panicking; production paths deny both lints.
mod tests {
    use super::*;

    #[test]
    fn token_table_names_are_unique_and_resolvable() {
        let mut names: Vec<&str> = TOKENS.iter().map(|(name, _)| *name).collect();
        names.sort_unstable();
        let unique = names.len();

        for (name, value) in TOKENS {
            assert!(!value.is_empty(), "{name} has an empty value");
            assert_eq!(lookup(name), Some(*value), "{name}");
        }

        names.dedup();
        assert_eq!(names.len(), unique);
    }

    #[test]
    fn resolve_template_substitutes_all_placeholders() {
        let cases: &[(&str, &str)] = &[
            ("plain", "plain"),
            ("[[token:color.text]]", COLOR_TEXT),
            (
                "a [[token:space.sm]] b [[token:space.xl]] c",
                "a 12px b 24px c",
            ),
            ("before [[token:radius.sm]]", "before 4px"),
            ("[[token:line-height.body]] after", "1.5 after"),
        ];

        for (source, expected) in cases {
            assert_eq!(resolve_template(source).unwrap(), *expected, "{source}");
        }
    }

    #[test]
    fn resolve_template_reports_unknown_and_unterminated_placeholders() {
        let unknown = resolve_template("x [[token:color.missing]] y").unwrap_err();
        assert_eq!(unknown, TokenError::Unknown("color.missing".to_string()));
        assert_eq!(unknown.to_string(), "unknown email token `color.missing`");

        let unterminated = resolve_template("x [[token:color.text").unwrap_err();
        assert_eq!(unterminated, TokenError::Unterminated);
        assert_eq!(unterminated.to_string(), "unterminated token placeholder");
    }

    fn parse_hex(value: &str) -> [f64; 3] {
        let hex = value.strip_prefix('#').expect("token color starts with #");
        assert_eq!(hex.len(), 6, "token color {value} is #rrggbb");
        let channel = |index: usize| {
            let byte = u8::from_str_radix(&hex[index..index + 2], 16).expect("hex channel");
            f64::from(byte) / 255.0
        };
        [channel(0), channel(2), channel(4)]
    }

    fn linear_channel(channel: f64) -> f64 {
        if channel <= 0.03928 {
            channel / 12.92
        } else {
            ((channel + 0.055) / 1.055).powf(2.4)
        }
    }

    fn relative_luminance(value: &str) -> f64 {
        let [red, green, blue] = parse_hex(value);
        0.2126 * linear_channel(red)
            + 0.7152 * linear_channel(green)
            + 0.0722 * linear_channel(blue)
    }

    fn contrast_ratio(foreground: &str, background: &str) -> f64 {
        let first = relative_luminance(foreground);
        let second = relative_luminance(background);
        let lighter = first.max(second);
        let darker = first.min(second);
        (lighter + 0.05) / (darker + 0.05)
    }

    #[test]
    fn contrast_math_known_values() {
        assert!((contrast_ratio(COLOR_SURFACE, COLOR_SURFACE) - 1.0).abs() < 1e-9);
        assert!((contrast_ratio("#ffffff", "#000000") - 21.0).abs() < 1e-9);
        assert!(relative_luminance("#000000").abs() < 1e-9);
        assert!((relative_luminance("#ffffff") - 1.0).abs() < 1e-9);
    }

    #[test]
    fn token_contrast_pairs_meet_wcag_thresholds() {
        let pairs: &[(&str, &str, &str, f64)] = &[
            ("body text on surface", COLOR_TEXT, COLOR_SURFACE, 4.5),
            ("link on surface", COLOR_LINK, COLOR_SURFACE, 4.5),
            (
                "action text on action background",
                COLOR_ACTION_TEXT,
                COLOR_ACTION_BACKGROUND,
                4.5,
            ),
            ("divider on surface", COLOR_DIVIDER, COLOR_SURFACE, 3.0),
        ];

        for (label, foreground, background, minimum) in pairs {
            let ratio = contrast_ratio(foreground, background);
            assert!(
                ratio >= *minimum,
                "{label}: {foreground} on {background} is {ratio:.2}:1, needs {minimum}:1"
            );
        }
    }
}
