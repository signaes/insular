//! Embedded overlay script and stylesheet for the gallery pages.
//!
//! This module intentionally holds only the two static asset constants; the
//! stylesheet is kept as one verbatim string so tests can inspect its tokens.

/// Live-reload overlay script for `insular gallery`.
pub(super) const OVERLAY_SCRIPT: &str = r#"
(function () {
  const source = new EventSource('/__gallery_events__');
  source.addEventListener('reload', () => location.reload());
})();
"#;

/// Minimal stylesheet for the gallery pages.
///
/// Colors are authored once as OKLCH palette tokens; dark mode is a token swap
/// over the semantic tokens, matching the gallery example theme.
pub(super) const GALLERY_CSS: &str = r#"
:root {
  color-scheme: var(--gallery-color-scheme);

  --gallery-palette-white: oklch(100% 0 0);
  --gallery-palette-slate-50: oklch(98.4% 0.003 247.9);
  --gallery-palette-slate-100: oklch(96.8% 0.007 247.9);
  --gallery-palette-slate-300: oklch(86.9% 0.02 252.9);
  --gallery-palette-slate-400: oklch(71.1% 0.035 256.8);
  --gallery-palette-slate-500: oklch(55.4% 0.041 257.4);
  --gallery-palette-slate-600: oklch(44.6% 0.037 257.3);
  --gallery-palette-slate-800: oklch(28% 0.037 260);
  --gallery-palette-slate-900: oklch(20.8% 0.04 265.8);
  --gallery-palette-blue-400: oklch(71.4% 0.143 254.6);
  --gallery-palette-blue-600: oklch(54.6% 0.215 262.9);
  --gallery-palette-red-300: oklch(80.8% 0.104 19.6);
  --gallery-palette-red-700: oklch(50.5% 0.191 27.5);

  --gallery-color-scheme: light;
  --gallery-color-bg: var(--gallery-palette-slate-50);
  --gallery-color-surface: var(--gallery-palette-white);
  --gallery-color-text: var(--gallery-palette-slate-900);
  --gallery-color-text-muted: var(--gallery-palette-slate-600);
  --gallery-color-border: var(--gallery-palette-slate-500);
  --gallery-color-accent: var(--gallery-palette-blue-600);
  --gallery-color-accent-foreground: var(--gallery-palette-white);
  --gallery-color-danger-text: var(--gallery-palette-red-700);
  --gallery-color-code-bg: var(--gallery-palette-slate-100);
  --gallery-color-focus: var(--gallery-palette-blue-600);

  --gallery-font-family-sans: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif;
  --gallery-text-sm: 0.875rem;
  --gallery-text-md: 1rem;
  --gallery-text-lg: 1.25rem;
  --gallery-text-xl: 1.5rem;
  --gallery-font-weight-medium: 500;
  --gallery-leading-normal: 1.5;

  --gallery-space-1: 0.125rem;
  --gallery-space-2: 0.25rem;
  --gallery-space-4: 0.5rem;
  --gallery-space-5: 0.625rem;
  --gallery-space-6: 0.75rem;
  --gallery-space-8: 1rem;
  --gallery-space-12: 1.5rem;
  --gallery-space-16: 2rem;
  --gallery-radius-sm: 0.25rem;
  --gallery-radius-lg: 0.5rem;
  --gallery-border-width-thin: 1px;
  --gallery-border-width-thick: 2px;
  --gallery-size-page: 60rem;
}

@media (prefers-color-scheme: dark) {
  :root {
    --gallery-color-scheme: dark;
    --gallery-color-bg: var(--gallery-palette-slate-900);
    --gallery-color-surface: var(--gallery-palette-slate-800);
    --gallery-color-text: var(--gallery-palette-slate-50);
    --gallery-color-text-muted: var(--gallery-palette-slate-300);
    --gallery-color-border: var(--gallery-palette-slate-400);
    --gallery-color-accent: var(--gallery-palette-blue-400);
    --gallery-color-accent-foreground: var(--gallery-palette-slate-900);
    --gallery-color-danger-text: var(--gallery-palette-red-300);
    --gallery-color-code-bg: var(--gallery-palette-slate-800);
    --gallery-color-focus: var(--gallery-palette-blue-400);
  }
}

*,
*::before,
*::after {
  box-sizing: border-box;
}

body.gallery {
  font-family: var(--gallery-font-family-sans);
  margin: 0;
  padding: 0;
  background: var(--gallery-color-bg);
  color: var(--gallery-color-text);
  line-height: var(--gallery-leading-normal);
}

:focus-visible {
  outline: var(--gallery-border-width-thick) solid var(--gallery-color-focus);
  outline-offset: var(--gallery-space-1);
}

header,
main {
  padding: var(--gallery-space-12);
  max-width: var(--gallery-size-page);
  margin: 0 auto;
}

header {
  border-bottom: var(--gallery-border-width-thin) solid var(--gallery-color-border);
  overflow-wrap: anywhere;
}

h1 {
  margin: 0 0 var(--gallery-space-4);
  font-size: var(--gallery-text-xl);
}

h2 {
  margin: var(--gallery-space-12) 0 var(--gallery-space-6);
  font-size: var(--gallery-text-lg);
}

nav a {
  color: var(--gallery-color-accent);
  text-decoration: none;
}

.meta {
  color: var(--gallery-color-text-muted);
  margin: 0;
}

.theme-toolbar {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: var(--gallery-space-4);
  margin: var(--gallery-space-6) 0;
}

.theme-toolbar label {
  display: inline-flex;
  align-items: center;
  gap: var(--gallery-space-4);
  color: var(--gallery-color-text-muted);
  font-size: var(--gallery-text-sm);
}

.theme-toolbar select,
.theme-toolbar button {
  font: inherit;
  padding: var(--gallery-space-2) var(--gallery-space-4);
  border: var(--gallery-border-width-thin) solid var(--gallery-color-border);
  border-radius: var(--gallery-radius-sm);
}

.theme-toolbar select {
  background: var(--gallery-color-surface);
  color: var(--gallery-color-text);
}

.theme-toolbar button {
  background: var(--gallery-color-accent);
  color: var(--gallery-color-accent-foreground);
  cursor: pointer;
}

.group {
  margin-bottom: var(--gallery-space-12);
}

.group h2 {
  margin: 0 0 var(--gallery-space-4);
  font-size: var(--gallery-text-md);
  text-transform: uppercase;
  color: var(--gallery-color-text-muted);
}

.group ul {
  list-style: none;
  margin: 0;
  padding: 0;
}

.group li {
  padding: var(--gallery-space-2) 0;
  overflow-wrap: anywhere;
}

.component-link {
  color: var(--gallery-color-accent);
  text-decoration: none;
  font-weight: var(--gallery-font-weight-medium);
}

.raw-link {
  color: var(--gallery-color-text-muted);
  font-size: var(--gallery-text-sm);
  margin-left: var(--gallery-space-4);
}

.empty {
  color: var(--gallery-color-text-muted);
}

.variant {
  border: var(--gallery-border-width-thin) solid var(--gallery-color-border);
  border-radius: var(--gallery-radius-lg);
  padding: var(--gallery-space-8);
  margin-bottom: var(--gallery-space-12);
}

.variant h2 {
  margin-top: 0;
}

.preview {
  border: var(--gallery-border-width-thick) dashed var(--gallery-color-border);
  border-radius: var(--gallery-radius-sm);
  padding: var(--gallery-space-8);
  margin: var(--gallery-space-4) 0 var(--gallery-space-8);
  background: var(--gallery-color-surface);
}

.props,
.diagnostic {
  background: var(--gallery-color-code-bg);
  padding: var(--gallery-space-6);
  border-radius: var(--gallery-radius-sm);
  overflow-x: auto;
  font-size: var(--gallery-text-sm);
}

.diagnostic {
  color: var(--gallery-color-danger-text);
}

@media (prefers-reduced-motion: reduce) {
  *,
  *::before,
  *::after {
    animation: none !important;
    scroll-behavior: auto !important;
    transition: none !important;
  }
}

@page {
  /* Chromium does not resolve var() in the page context. */
  margin: 2cm;
}

@media print {
  :root {
    --gallery-color-scheme: light;
    --gallery-color-bg: var(--gallery-palette-white);
    --gallery-color-text: var(--gallery-palette-slate-900);
    --gallery-color-text-muted: var(--gallery-palette-slate-600);
    --gallery-color-border: var(--gallery-palette-slate-500);
    --gallery-color-accent: var(--gallery-palette-blue-600);
    --gallery-color-accent-foreground: var(--gallery-palette-white);
    --gallery-color-code-bg: var(--gallery-palette-slate-50);
  }

  body.gallery {
    max-width: none;
    margin: 0;
  }

  body > header,
  .theme-toolbar,
  details {
    display: none;
  }

  .variant {
    border: var(--gallery-border-width-thin) solid var(--gallery-color-border);
    break-inside: avoid;
  }
}
"#;
