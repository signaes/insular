# Email composition with `insular-email`

`insular-email` is a separate crate that renders insular components to
email-client-safe HTML. It is inspired by react.email's component model but
keeps insular's HTML-first authoring: you write `.html` templates, compose them
with components, and receive a string of HTML suitable for sending through an
email provider.

## When to use it

Use `insular-email` when you need to generate transactional or marketing email
HTML from a Rust backend, job worker, or CLI. It is **not** for rendering web
pages: it strips JavaScript, islands, salt, bridge, and all `data-insular-*`
runtime artifacts from the output.

## Installation

The email surface is opt-in. Build or install the CLI with the `email` feature:

```sh
cargo install insular-cli --version 0.6.0-alpha.12 --features email
```

For a local checkout, use `cargo install --path crates/insular-cli --features email`
instead.

Or use it as a library in your own crate (it is currently distributed with the
repository rather than published to crates.io):

```toml
[dependencies]
insular-email = { path = "../insular/crates/insular-email" }
```

## Rust API

```rust
use insular_email::{EmailTemplate, EmailProps};
use std::path::Path;

let template = EmailTemplate::load(Path::new("emails/welcome.html"))?;
let props = EmailProps::from_json(r#"{"name":"Ada"}"#)?;
let html = template.render(&props)?;
```

`EmailProps::from_json` requires a JSON object. You can also build props
programmatically:

```rust
let mut props = EmailProps::new();
props.insert("name", "Ada");
let html = template.render(&props)?;
```

## CLI

```sh
insular email render emails/welcome.html --props '{"name":"Ada"}'
insular email render emails/welcome.html --props '{"name":"Ada"}' --out dist/welcome.html
```

When `--out` is omitted the HTML is printed to stdout. When provided, the file
is written and a short success message is printed.

## Authoring email templates

Email templates are normal insular `.html` files. You can use:

- Regular HTML
- Text interpolation: `{{ name }}`
- Attribute interpolation
- `:if`, `:else-if`, `:else`, `:each`, `:html`
- The built-in `email-*` components listed below
- Your own components imported with `<link rel="insular-import" href="...">`

### Built-in components

All built-ins use **inline styles only** and table-based markup for broad email
client compatibility. They are available without explicit imports.

| Component | Purpose |
|---|---|
| `<email-container>` | Full-width outer wrapper with optional padding and alignment |
| `<email-section>` | Centered content block (default 600px) with padding and background |
| `<email-row>` | Table row wrapper for columns |
| `<email-column>` | Column inside a row |
| `<email-text>` | Paragraph with configurable font, size, line-height, and color |
| `<email-button>` | Bulletproof button with padded link |
| `<email-image>` | Image with `src`, `alt`, `width`, `height` |
| `<email-link>` | Inline link with configurable color |
| `<email-divider>` | Horizontal divider with configurable color and height |

### Example welcome email

```html
<email-container>
  <email-section>
    <email-text>Hi {{ name }},</email-text>
    <email-text>Welcome to {{ product }}. Get started by clicking the button below.</email-text>
    <email-button href="{{ cta_url }}">Get started</email-button>
    <email-divider></email-divider>
    <email-text font_size="14px" color="#666666">
      Need help? <email-link href="{{ support_url }}">Contact support</email-link>.
    </email-text>
  </email-section>
</email-container>
```

### Default values

Email templates can use the `default()` function or the `??` coalesce operator
to provide fallbacks:

```html
<email-button href="{{ cta_url ?? '#' }}">Click</email-button>
<email-text color="{{ color ?? '#333333' }}">Hello</email-text>
```

## Boilerplate wrapper

If your template is not already a full HTML document, `EmailTemplate::render`
wraps it in a minimal email boilerplate:

- XHTML 1.0 Transitional doctype
- `Content-Type` and viewport meta tags
- MSO conditional XML for Outlook
- `<body style="margin:0;padding:0;background-color:#ffffff;">`

The `<title>` is taken from a `<title>` element in the template, the `title`
prop, or the `subject` prop, in that order. If none are present the title is
empty.

## What is removed

The renderer strips everything that is unsafe or irrelevant for email clients:

- `<script>` and `<style>` elements
- `data-insular-*` attributes (islands, salt, bridge, component stamps)
- `:island`, salt (`@click`, etc.), and bridge directives

## Scope and limitations

- CSS is not inlined from stylesheets. Components must own their inline styles.
- No plain-text fallback is generated yet.
- No preview UI or Litmus-style client testing is included.
