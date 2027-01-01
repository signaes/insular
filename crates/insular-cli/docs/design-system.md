# Design-system tokens

Insular projects can declare design tokens in a single `DESIGN.md` file. The
build reads the YAML front matter using the shared `design-md` 0.2.0 generic
parser and flattener, then emits `out/insular-tokens.css`, linked before theme
files so themes can reference or override tokens.

## File location

The build looks for `DESIGN.md` at the site root. You can point to another file
with `insular.json`:

```json
{
  "design": {
    "system": "brand/DESIGN.md"
  }
}
```

## Front matter format

```markdown
---
colors:
  primary: '#1A1C2E'
  secondary: '#6C7278'
  gray:
    100: '#f8f9fa'
    900: '#212529'
spacing:
  md: 1rem
  lg: 2rem
radius:
  md: 0.5rem
typography:
  body-md:
    fontFamily: 'Public Sans'
    fontSize: 1rem
  h1:
    fontFamily: 'Public Sans'
    fontSize: 3rem
    fontWeight: 700
    lineHeight: 1.1
    letterSpacing: -0.02em
components:
  button-primary:
    backgroundColor: '{colors.primary}'
    textColor: '#FFFFFF'
---

# Design system

Prose follows the closing `---`. Only the front matter is parsed for tokens.
```

## Generated CSS

```css
:root {
  --color-primary: #1A1C2E;
  --color-secondary: #6C7278;
  --color-gray-100: #f8f9fa;
  --color-gray-900: #212529;
  --spacing-md: 1rem;
  --spacing-lg: 2rem;
  --radius-md: 0.5rem;
  --typography-body-md-font-family: 'Public Sans', system-ui, ...;
  --typography-body-md-font-size: 1rem;
  --typography-body-md-font-weight: 400;
  --typography-body-md-line-height: 1.5;
  --typography-body-md-letter-spacing: normal;
  --typography-h1-font-family: 'Public Sans', system-ui, ...;
  --typography-h1-font-size: 3rem;
  --typography-h1-font-weight: 700;
  --typography-h1-line-height: 1.1;
  --typography-h1-letter-spacing: -0.02em;
  --component-button-primary-background-color: var(--color-primary);
  --component-button-primary-text-color: #FFFFFF;
}
```

Rules:

- Top-level mapping sections are flattened with a singularized prefix:
  `colors.primary` becomes `--color-primary`.
- Nested mappings keep their path: `colors.gray.100` becomes
  `--color-gray-100`.
- `typography` entries expand to five properties with defaults:
  `font-family`, `font-size`, `font-weight`, `line-height`, and
  `letter-spacing`.
- `components` entries produce `--component-<name>-<kebab-property>` tokens.
- Token references like `{colors.primary}` resolve to `var(--color-primary)`.

## Layering with `css.tokens`

Tokens declared in `insular.json` under `css.tokens` are written before
`DESIGN.md` tokens in the same file:

```json
{
  "css": {
    "tokens": {
      "brand": "rebeccapurple"
    }
  }
}
```

Use `css.tokens` for legacy/fallback values; `DESIGN.md` can then override or
extend them.

## Converting colors to OKLCH

Use the CLI to convert hex colors in CSS and `DESIGN.md` to OKLCH while
preserving the original hex in a comment:

```sh
# Preview changes
insular convert colors --to oklch style.css DESIGN.md

# Apply changes
insular convert colors --to oklch --write style.css DESIGN.md
```

Directory inputs are walked in sorted order (file name, tie-broken by full
path), so preview output and file writes are deterministic.

After conversion, `DESIGN.md` values look like:

```yaml
colors:
  primary: oklch(23.364408% 0.03477955 278.47635deg) # hex: #1A1C2E
```

The YAML comment preserves the original hex for reference and the oklch value
is what the build reads.
