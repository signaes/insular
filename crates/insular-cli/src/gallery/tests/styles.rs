use super::*;

#[test]
fn gallery_css_uses_oklch_tokens_and_token_swap_dark_mode() {
    assert!(!GALLERY_CSS.contains('#'), "raw hex color literal found");
    assert!(
        !GALLERY_CSS.contains("rgb(") && !GALLERY_CSS.contains("rgba("),
        "non-OKLCH color function found"
    );
    assert!(
        GALLERY_CSS.contains("oklch("),
        "expected OKLCH palette tokens"
    );
    assert!(
        GALLERY_CSS.contains("overflow-wrap: anywhere;"),
        "header paths must wrap on narrow viewports"
    );

    for line in GALLERY_CSS.lines() {
        let trimmed = line.trim();
        if !trimmed.starts_with("--") {
            continue;
        }
        let name = trimmed.split(':').next().expect("custom property name");
        assert!(
            name.starts_with("--gallery-"),
            "gallery tokens must stay namespaced from component themes, got: {name}"
        );
    }

    let dark_start = GALLERY_CSS
        .find("@media (prefers-color-scheme: dark)")
        .expect("dark mode media query");
    let dark_rest = &GALLERY_CSS[dark_start..];
    let dark_end = dark_rest
        .find("\n}\n")
        .expect("closing brace of dark media query")
        + 3;
    let dark_block = &dark_rest[..dark_end];

    for line in dark_block.lines() {
        let trimmed = line.trim();
        let is_wrapper = trimmed.is_empty()
            || trimmed == "@media (prefers-color-scheme: dark) {"
            || trimmed == ":root {"
            || trimmed == "}";
        assert!(
            is_wrapper || trimmed.starts_with("--"),
            "dark mode must only swap custom properties, got: {trimmed}"
        );
    }
}
