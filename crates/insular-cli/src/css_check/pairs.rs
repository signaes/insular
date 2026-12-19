//! Contrast pairs checked for every theme token set.

pub(super) struct ContrastPair {
    pub(super) fg: &'static str,
    pub(super) bg: &'static str,
    pub(super) min: f64,
    pub(super) label: &'static str,
}

pub(super) const CONTRAST_PAIRS: &[ContrastPair] = &[
    ContrastPair {
        fg: "--color-text",
        bg: "--color-bg",
        min: 4.5,
        label: "body text on page",
    },
    ContrastPair {
        fg: "--color-text",
        bg: "--color-surface",
        min: 4.5,
        label: "body text on surface",
    },
    ContrastPair {
        fg: "--color-text",
        bg: "--color-surface-muted",
        min: 4.5,
        label: "body text on muted surface",
    },
    ContrastPair {
        fg: "--color-text",
        bg: "--color-surface-hover",
        min: 4.5,
        label: "body text on hover surface",
    },
    ContrastPair {
        fg: "--color-text-muted",
        bg: "--color-bg",
        min: 4.5,
        label: "muted text on page",
    },
    ContrastPair {
        fg: "--color-text-muted",
        bg: "--color-surface",
        min: 4.5,
        label: "muted text on surface",
    },
    ContrastPair {
        fg: "--color-text-muted",
        bg: "--color-surface-muted",
        min: 4.5,
        label: "muted text on muted surface",
    },
    ContrastPair {
        fg: "--color-text-muted",
        bg: "--color-surface-hover",
        min: 4.5,
        label: "muted text on hover surface",
    },
    ContrastPair {
        fg: "--color-primary-foreground",
        bg: "--color-primary",
        min: 4.5,
        label: "primary button text",
    },
    ContrastPair {
        fg: "--color-accent-foreground",
        bg: "--color-accent",
        min: 4.5,
        label: "accent button text",
    },
    ContrastPair {
        fg: "--color-danger-foreground",
        bg: "--color-danger",
        min: 4.5,
        label: "destructive button text",
    },
    ContrastPair {
        fg: "--color-danger-text",
        bg: "--color-danger-surface",
        min: 4.5,
        label: "destructive alert text",
    },
    ContrastPair {
        fg: "--color-disabled-foreground",
        bg: "--color-disabled-bg",
        min: 4.5,
        label: "disabled control text",
    },
    ContrastPair {
        fg: "--color-border",
        bg: "--color-bg",
        min: 3.0,
        label: "border on page",
    },
    ContrastPair {
        fg: "--color-border",
        bg: "--color-surface",
        min: 3.0,
        label: "border on surface",
    },
    ContrastPair {
        fg: "--color-border",
        bg: "--color-surface-muted",
        min: 3.0,
        label: "border on muted surface",
    },
    ContrastPair {
        fg: "--color-border",
        bg: "--color-surface-hover",
        min: 3.0,
        label: "border on hover surface",
    },
    ContrastPair {
        fg: "--color-danger-border",
        bg: "--color-danger-surface",
        min: 3.0,
        label: "destructive border",
    },
    ContrastPair {
        fg: "--color-focus",
        bg: "--color-bg",
        min: 3.0,
        label: "focus ring on page",
    },
    ContrastPair {
        fg: "--color-focus",
        bg: "--color-surface",
        min: 3.0,
        label: "focus ring on surface",
    },
];

pub(super) fn pair_key(pair: &ContrastPair) -> String {
    format!("{} on {}", pair.fg, pair.bg)
}
