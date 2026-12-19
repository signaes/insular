//! OKLCH linear-RGB luminance and contrast ratio math.
//!
//! `mrk-css` parses colors but does not expose its WCAG contrast helpers; the
//! checker keeps the same OKLCH linear-RGB math as the JavaScript checker so
//! reported ratios stay identical.

use super::oklch::Oklch;

/// Convert OKLCH to clamped linear sRGB.
pub(super) fn oklch_to_linear_rgb(color: &Oklch) -> [f64; 3] {
    let radians = color.hue.to_radians();
    let a = color.chroma * radians.cos();
    let b = color.chroma * radians.sin();
    let l_prime = color.lightness + 0.3963377774 * a + 0.2158037573 * b;
    let m_prime = color.lightness - 0.1055613458 * a - 0.0638541728 * b;
    let s_prime = color.lightness - 0.0894841775 * a - 1.291485548 * b;
    let l = l_prime * l_prime * l_prime;
    let m = m_prime * m_prime * m_prime;
    let s = s_prime * s_prime * s_prime;
    let channels = [
        4.0767416621 * l - 3.3077115913 * m + 0.2309699292 * s,
        -1.2684380046 * l + 2.6097574011 * m - 0.3413193965 * s,
        -0.0041960863 * l - 0.7034186147 * m + 1.707614701 * s,
    ];
    channels.map(|channel| channel.clamp(0.0, 1.0))
}

/// Relative luminance from OKLCH.
pub(super) fn relative_luminance(color: &Oklch) -> f64 {
    let [r, g, b] = oklch_to_linear_rgb(color);
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

/// WCAG-style contrast ratio between two OKLCH colors.
pub(super) fn contrast_ratio(foreground: &Oklch, background: &Oklch) -> f64 {
    let a = relative_luminance(foreground);
    let b = relative_luminance(background);
    let lighter = a.max(b);
    let darker = a.min(b);
    (lighter + 0.05) / (darker + 0.05)
}
