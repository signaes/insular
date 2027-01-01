# Design system and tokens

**Status:** specification  
**Date:** 2026-11-08  
**Scope:** how `insular` consumes design tokens, with a focus on the Google
Labs [DESIGN.md](https://github.com/google-labs-code/design.md) format.

## Context

`insular` already has a working token convention (PLAN.md decision 111):

- Sites own primitive and semantic tokens as hand-written CSS variables.
- Components own component tokens with semantic fallbacks.
- Themes are CSS files declared in `insular.json` and linked into every page.
- `css.tokens` in `insular.json` generates a flat `:root` block as
  `out/insular-tokens.css`.

This specification adds first-class support for `DESIGN.md` as the token
source.

## Principles

1. **One `DESIGN.md` per project.** Multi-brand or multi-mode token sets are
   out of scope for this round.
2. **Tokens are CSS variables.** Every design decision becomes a custom
   property so it can be overridden per site, per component, or per element.
3. **No magic classes.** Components reference `var(--*)` directly. No `.type-*`
   utility classes are generated.
4. **Font loading is explicit.** `insular` does not fetch fonts automatically;
   use literal `<link>` tags for external fonts and `static()` for self-hosted
   assets.
5. **Backwards compatible.** The existing `css.tokens` path keeps working.

## DESIGN.md discovery

If `DESIGN.md` exists at the site root, it is used automatically. Optionally it
can be configured explicitly:

```json
{
  "design": {
    "system": "design/DESIGN.md"
  }
}
```

Only the YAML front matter is consumed by the build. The markdown body is
preserved for agents and can be surfaced by `insular docs` later.

## Token mapping

DESIGN.md tokens map to CSS custom properties using a flat, dashed namespace.
Scalar tokens become `--<section>-<name>`:

```yaml
---
colors:
  primary: "#1A1C2E"
  secondary: "#6C7278"
  neutral: "#F7F5F2"
rounded:
  sm: 4px
  md: 8px
spacing:
  sm: 8px
  md: 16px
components:
  button-primary:
    backgroundColor: "{colors.primary}"
    textColor: "#FFFFFF"
    rounded: "{rounded.sm}"
    padding: "{spacing.sm}"
---
```

Generated CSS (`out/insular-tokens.css`):

```css
:root {
  --color-primary: #1A1C2E;
  --color-secondary: #6C7278;
  --color-neutral: #F7F5F2;
  --rounded-sm: 4px;
  --rounded-md: 8px;
  --spacing-sm: 8px;
  --spacing-md: 16px;

  --component-button-primary-background-color: #1A1C2E;
  --component-button-primary-text-color: #FFFFFF;
  --component-button-primary-rounded: 4px;
  --component-button-primary-padding: 8px;
}
```

References like `{colors.primary}` are resolved at build time. Unresolved
references are reported as diagnostics.

## Typography tokens

Typography tokens are objects with optional fields. Each supported field
becomes a CSS custom property:

```yaml
---
typography:
  h1:
    fontFamily: "Public Sans"
    fontSize: 3rem
    fontWeight: 700
    lineHeight: 1.2
    letterSpacing: -0.02em
  body-md:
    fontFamily: "Public Sans"
    fontSize: 1rem
---
```

Generated CSS:

```css
:root {
  --typography-h1-font-family: "Public Sans", system-ui, -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif;
  --typography-h1-font-size: 3rem;
  --typography-h1-font-weight: 700;
  --typography-h1-line-height: 1.2;
  --typography-h1-letter-spacing: -0.02em;

  --typography-body-md-font-family: "Public Sans", system-ui, -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif;
  --typography-body-md-font-size: 1rem;
  --typography-body-md-font-weight: 400;
  --typography-body-md-line-height: 1.5;
  --typography-body-md-letter-spacing: normal;
}
```

Supported fields: `fontFamily`, `fontSize`, `fontWeight`, `lineHeight`,
`letterSpacing`. Unknown fields are ignored with a warning.

Defaults when a field is omitted:

| Field | Default |
|---|---|
| `fontFamily` | `system-ui, -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, sans-serif` |
| `fontSize` | `1rem` |
| `fontWeight` | `400` |
| `lineHeight` | `1.5` |
| `letterSpacing` | `normal` |

`fontFamily` values are wrapped in quotes and appended with the system font
stack so a missing custom font degrades gracefully. If the value already ends
with a generic family (`sans-serif`, `serif`, `monospace`, `cursive`,
`fantasy`, `system-ui`), the system stack is not appended.

### How components consume typography

Components reference the variables directly in their CSS:

```css
.card-title {
  font-family: var(--typography-h2-font-family);
  font-size: var(--typography-h2-font-size);
  font-weight: var(--typography-h2-font-weight);
  line-height: var(--typography-h2-line-height);
  letter-spacing: var(--typography-h2-letter-spacing);
}
```

This is verbose but explicit. No shorthand or utility-class generation is
planned.

### Font loading

`insular` does not fetch fonts automatically because font licensing and loading
strategy vary by project. Use literal `<link>` tags for external fonts and
`static()` for self-hosted assets:

```html
<link rel="preconnect" href="https://fonts.googleapis.com">
<link rel="stylesheet" href="https://fonts.googleapis.com/css2?family=Public+Sans:wght@400;700&display=swap">
```

```css
@font-face {
  font-family: "Public Sans";
  src: url("{{ static('fonts/public-sans.woff2') }}") format("woff2");
  font-weight: 400;
  font-display: swap;
}
```

### Responsive typography

For v1, responsive sizing is done with `clamp()` inside the token value:

```yaml
---
typography:
  h1:
    fontSize: "clamp(2rem, 5vw + 1rem, 3.5rem)"
---
```

The value is emitted verbatim. Later we can add a `responsive` object that
generates `clamp()` from min/max/breakpoint tokens.

## Backwards-compatible JSON path

The existing `css.tokens` object/path keeps working and produces the same
`out/insular-tokens.css`. If both `css.tokens` and `DESIGN.md` are present,
DESIGN.md tokens are layered **after** the JSON tokens, so JSON can provide
legacy/fallback values.

## Token validation

`insular check` runs a token pass:

1. Collect every `--*` definition from generated tokens, theme CSS files, and
   component CSS siblings.
2. Collect every `var(--*)` reference in component CSS.
3. Report undefined references as warnings or errors, configurable via
   `css.token_check: warn | error | off`.

## Component token manifest (optional, v2.1)

A component can declare the tokens it consumes in `<name>.config.json`:

```json
{
  "css": {
    "scope": "local",
    "tokens": {
      "bg": { "default": "var(--color-surface-primary)" },
      "radius": { "default": "var(--rounded-md)" }
    }
  }
}
```

The build can then generate `--card-bg` and `--card-radius` defaults and warn
when the referenced semantic/primitive tokens are missing.

## Parsing strategy

`design-md` 0.2.0 owns generic DESIGN.md parsing and token flattening, and
Markdown front matter uses the maintained `yaml_serde` 0.10 continuation of
`serde_yaml`; the deprecated `serde_yaml` 0.9 crate is no longer a dependency.
Public behavior is unchanged.

The `@google/design.md` CLI can still be invoked by users for lint/diff;
`insular` does not need to wrap it.

## Email tokens

Email output is a separate delivery target: email clients strip or ignore
external stylesheets and do not reliably support CSS custom properties or
`oklch()`. `insular-email` therefore keeps a named token table in
`crates/insular-email/src/tokens.rs` for colors, spacing, type, radius, border
width, and layout defaults, and renders built-in `email-*` components and the
boilerplate body style from it with inline `style` attributes (the CSS-05
exception recorded in `PLAN.md` §11 row 217).

Built-in template sources reference tokens as `[[token:name]]` and
`BuiltinDir::create` substitutes the table values before the analyzer reads the
component files, failing on unknown or unterminated placeholders. Raw hex
values live only in the token table; tests assert no raw hex, length, or font
literals in built-in templates and verify WCAG contrast for the text, link,
button, and divider token pairs (4.5:1 for text, 3:1 for the divider).
