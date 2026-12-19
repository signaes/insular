//! Explicit per-project contrast waivers.

pub(super) type Waiver = (&'static str, &'static str);

pub(super) const BACKEND_AXUM_WAIVERS: &[Waiver] = &[
    (
        "--color-text on --color-surface-muted",
        "backend-axum does not define --color-surface-muted",
    ),
    (
        "--color-text on --color-surface-hover",
        "backend-axum does not define --color-surface-hover",
    ),
    (
        "--color-text-muted on --color-surface-muted",
        "backend-axum does not define --color-surface-muted",
    ),
    (
        "--color-text-muted on --color-surface-hover",
        "backend-axum does not define --color-surface-hover",
    ),
    (
        "--color-primary-foreground on --color-primary",
        "backend-axum has no primary button",
    ),
    (
        "--color-accent-foreground on --color-accent",
        "backend-axum has no accent button",
    ),
    (
        "--color-danger-foreground on --color-danger",
        "backend-axum has no destructive button",
    ),
    (
        "--color-danger-text on --color-danger-surface",
        "backend-axum has no destructive alert",
    ),
    (
        "--color-disabled-foreground on --color-disabled-bg",
        "backend-axum has no disabled control",
    ),
    (
        "--color-border on --color-surface-muted",
        "backend-axum does not define --color-surface-muted",
    ),
    (
        "--color-border on --color-surface-hover",
        "backend-axum does not define --color-surface-hover",
    ),
    (
        "--color-danger-border on --color-danger-surface",
        "backend-axum has no destructive alert",
    ),
];

pub(super) const SITE_WAIVERS: &[Waiver] = &[
    (
        "--color-text on --color-surface",
        "site does not define surface tokens",
    ),
    (
        "--color-text on --color-surface-muted",
        "site does not define surface tokens",
    ),
    (
        "--color-text on --color-surface-hover",
        "site does not define surface tokens",
    ),
    (
        "--color-text-muted on --color-surface",
        "site does not define surface tokens",
    ),
    (
        "--color-text-muted on --color-surface-muted",
        "site does not define surface tokens",
    ),
    (
        "--color-text-muted on --color-surface-hover",
        "site does not define surface tokens",
    ),
    (
        "--color-primary-foreground on --color-primary",
        "site has no button tokens",
    ),
    (
        "--color-accent-foreground on --color-accent",
        "site has no button tokens",
    ),
    (
        "--color-danger-foreground on --color-danger",
        "site has no button tokens",
    ),
    (
        "--color-danger-text on --color-danger-surface",
        "site has no alert tokens",
    ),
    (
        "--color-disabled-foreground on --color-disabled-bg",
        "site has no disabled control",
    ),
    (
        "--color-border on --color-surface",
        "site does not define surface tokens",
    ),
    (
        "--color-border on --color-surface-muted",
        "site does not define surface tokens",
    ),
    (
        "--color-border on --color-surface-hover",
        "site does not define surface tokens",
    ),
    (
        "--color-danger-border on --color-danger-surface",
        "site has no alert tokens",
    ),
    (
        "--color-focus on --color-surface",
        "site does not define surface tokens",
    ),
];
