# Email composition with `insular-email`

`insular-email` is a separate crate that renders insular components to
email-client-safe HTML. It is inspired by react.email's component model but
keeps insular's component authoring: you write `.html` templates or static
`.tsx` email components/templates, compose them with the built-in `email-*`
components, and receive a string of HTML suitable for sending through an email
provider.

## When to use it

Use `insular-email` when you need to generate transactional or marketing email
HTML from a Rust backend, job worker, or CLI. It is **not** for rendering web
pages: it strips JavaScript, islands, salt, bridge, and all `data-insular-*`
runtime artifacts from the output. TSX email modules are validated against an
email-safe subset before rendering, so browser-only features are rejected with
located diagnostics instead of being silently dropped.

## Installation

The email surface is opt-in. Build or install the CLI with the `email` feature:

```sh
cargo install insular-cli --version 0.6.0-alpha.14 --features email
```

For a local checkout, use `cargo install --path crates/insular-cli --features email`
instead.

Or use it as a library from crates.io:

```toml
[dependencies]
insular-email = "0.6.0-alpha.14"
```

For a local checkout of this repository, use
`insular-email = { path = "../insular/crates/insular-email" }` instead.

## Rust API

`EmailTemplate::load` accepts both `.html` and `.tsx` templates:

```rust
use insular_email::{EmailTemplate, EmailProps};
use std::path::Path;

let template = EmailTemplate::load(Path::new("emails/welcome.tsx"))?;
let props = EmailProps::from_json(r#"{"name":"Ada"}"#)?;
let html = template.render(&props)?;
```

`EmailTemplate::render` is deterministic: the same template and props produce
byte-identical output. `EmailProps::from_json` requires a JSON object. You can
also build props programmatically:

```rust
let mut props = EmailProps::new();
props.insert("name", "Ada");
let html = template.render(&props)?;
```

Invalid TSX email modules fail with `EmailError::Diagnostics`, containing one
formatted `path:line:column: message` entry per finding. All findings in the
entry file and its imported TSX components are collected in one pass.

## CLI

```sh
insular email render emails/welcome.html --props '{"name":"Ada"}'
insular email render emails/welcome.tsx --props '{"name":"Ada"}' --out dist/welcome.html
insular email types --out .insular/email.d.ts
```

When `--out` is omitted the rendered HTML (or declaration text for `types`) is
printed to stdout. When provided, the file is written and a short success
message is printed. `types` prints the ambient TypeScript declarations for
`@insular/email` TSX authoring.

## Authoring HTML email templates

Email templates are normal insular `.html` files. You can use:

- Regular HTML
- Text interpolation: `{{ name }}`
- Attribute interpolation
- `:if`, `:else-if`, `:else`, `:each`, `:html`
- The built-in `email-*` components listed below
- Your own components imported with `<link rel="insular-import" href="...">`

### Built-in components

All built-ins use **inline styles only** and table-based markup for broad email
client compatibility. They are available without explicit imports in both HTML
and TSX.

| Component | TSX named import | Purpose |
|---|---|---|
| `<email-container>` | `EmailContainer` | Full-width outer wrapper with optional padding and alignment |
| `<email-section>` | `EmailSection` | Centered content block (default 600px) with padding and background |
| `<email-row>` | `EmailRow` | Table row wrapper for columns |
| `<email-column>` | `EmailColumn` | Column inside a row |
| `<email-text>` | `EmailText` | Paragraph with configurable font, size, line-height, and color |
| `<email-button>` | `EmailButton` | Bulletproof button with padded link |
| `<email-image>` | `EmailImage` | Image with `src`, `alt`, `width`, `height` |
| `<email-link>` | `EmailLink` | Inline link with configurable color |
| `<email-divider>` | `EmailDivider` | Horizontal divider with configurable color and height |

### Tokens and inline styles

Email clients strip or ignore external stylesheets and do not reliably support
CSS custom properties or `oklch()`, so generated email markup keeps inline
`style` attributes. This is the documented exception to CSS-05 (no inline
`style=`) recorded in `PLAN.md` §11 row 217. The values are not hardcoded in
templates: `insular-email` owns a named token table in
`crates/insular-email/src/tokens.rs`, and the built-in components and
boilerplate render their defaults from it.

| Token | Default | Used by |
|---|---|---|
| `color.surface` | `#ffffff` | Section background, button text, boilerplate body |
| `color.text` | `#333333` | Text color |
| `color.action.background` | `#000000` | Button background |
| `color.action.text` | `#ffffff` | Button text |
| `color.link` | `#0066cc` | Link color |
| `color.divider` | `#8c8c8c` | Divider border (3:1 contrast on the white surface) |
| `space.none` | `0` | Container padding, text margin, divider padding, boilerplate |
| `space.sm` | `12px` | Button vertical padding |
| `space.md` | `16px` | Text bottom margin, divider vertical padding |
| `space.lg` | `20px` | Section padding |
| `space.xl` | `24px` | Button horizontal padding |
| `radius.sm` | `4px` | Button corner radius |
| `border.thin` | `1px` | Divider height |
| `layout.content-width` | `600` | Section width default (emitted with `px`) |
| `layout.column-width` | `50%` | Column width default |
| `outlook.table-offset` | `0pt` | Outlook table spacing reset |
| `font.family.sans` | `Arial, sans-serif` | Text font family |
| `font.size.body` | `16px` | Text font size |
| `line-height.body` | `1.5` | Text line height |

Every value can still be overridden per invocation with the component prop
(`padding`, `bg`, `color`, `font_size`, `radius`, ...). Contrast tests check
the text, link, and button pairs at 4.5:1 and the divider at 3:1 against the
surface token.

### Example HTML welcome email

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

## Authoring TSX email templates and components

A `.tsx` email template or component is a static module using the `defineEmail`
contract from `@insular/email`. Export the descriptor as a named export (the
name is the component tag used when imported by other templates); export it as
default when it is loaded directly.

```tsx
import {
  defineEmail,
  EmailButton,
  EmailSection,
  EmailText,
} from "@insular/email";

export type Props = {
  name: string;
  items: { label: string; url: string }[];
};

export const WelcomeEmail = defineEmail<Props>({
  name: "welcome",
  render: ({ props }) => (
    <email-container>
      <email-section>
        <EmailText>Hi {props.name}</EmailText>
        {props.items.length > 0 ? (
          <EmailText>{props.items.length} links below.</EmailText>
        ) : null}
        {props.items.map((item) => (
          <EmailButton href={item.url}>{item.label}</EmailButton>
        ))}
      </email-section>
    </email-container>
  ),
});

export default WelcomeEmail;
```

A local TSX component follows the same contract and is imported with a default
import; a local `.html` component (existing insular component syntax) can be
imported the same way. Relative `.json` imports supply static data:

```tsx
// emails/footer.tsx
import { defineEmail, EmailText } from "@insular/email";

export type Props = { label?: string };

export const Footer = defineEmail<Props>({
  name: "email-footer",
  render: ({ props }) => (
    <email-section>
      <slot />
      <EmailText>{props.label ?? "Default footer"}</EmailText>
    </email-section>
  ),
});

export default Footer;
```

```tsx
// emails/welcome.tsx
import { defineEmail, EmailContainer, EmailText } from "@insular/email";
import Footer from "./footer.tsx";

export const WelcomeEmail = defineEmail({
  name: "welcome",
  render: ({ props }: any) => (
    <EmailContainer>
      <EmailText>Hi {props.name}</EmailText>
      <Footer label={props.note}>
        <EmailText>Extra content goes into the default slot</EmailText>
        <template slot="fineprint">
          <EmailText>Named slot content</EmailText>
        </template>
      </Footer>
    </EmailContainer>
  ),
});

export default WelcomeEmail;
```

### Supported TSX surface

- **Props:** declared as `export type Props = { ... }` and read in `render` as
  `props.name` / `{props.name}`; interpolation is escaped by default, `??`
  supplies defaults, and the same declarative expression subset as HTML
  templates is supported.
- **Conditionals:** ternary `cond ? <element/> : null` and logical
  `cond && <element/>`.
- **Lists:** `.map()` over a prop list, with optional index:
  `props.items.map((item, index) => ...)`.
- **Slots:** `<slot>` (default) and `<slot name="fineprint">` (named) with
  fallback content; invoke a component with children for the default slot and
  `<template slot="fineprint">...</template>` for named slots.
- **Built-ins:** use direct lowercase tags such as `<email-button>` or named
  imports such as `EmailButton` (aliases work) from `@insular/email`. Props use
  the same names as the HTML components (`href`, `font_size`, `padding`, ...).
- **Local components and data:** default-import local `.tsx` email components
  (explicit `.tsx` or extensionless) and local `.html` components; import
  relative `.json` files for static data. Every reachable local `.tsx`
  component is validated and lowered together, and cycles are reported.
- **Fragments and markup:** fragments (`<>...</>`) and email-safe standard HTML
  elements such as `table`, `div`, `p`, `span`, `a`, `img`, headings and lists.

### Email-safe subset and diagnostics

The TSX email toolchain reuses the Rust-only Insular TSX parser, lowering,
semantic checks and email template evaluation, with a strict email-safe subset.
Unsupported constructs report `path:line:column: message` diagnostics and no
HTML is produced:

- **Static only:** `defineEmail` accepts only static `name` and `render`;
  `state`, `transitions`, `lifecycle`, `events` and unknown options are
  rejected. Email output has no client runtime.
- **Imports:** only `@insular/email` (`defineEmail` and built-in `Email*`
  exports) or relative `.tsx`, `.html` and `.json` files are allowed. Bare
  packages, other `@insular/*` specifiers (including `@insular/runtime`),
  `node_modules`, absolute paths and URLs are rejected. Re-exports and non-default
  component imports are rejected.
- **Markup:** standard email-safe HTML elements, built-in `email-*` components,
  imported components, `<slot>` and `<template slot=...>` are allowed.
  Controls and web-only elements (`form`, `input`, `button`, `select`,
  `textarea`, `script`, `style`, `iframe`, `svg`, `audio`, `video`, `canvas`,
  `meta`, `link`, ...) and unknown/arbitrary tags are rejected.
- **Attributes:** spread attributes, islands (`island`), salt/bridge bindings,
  `data-insular-*` attributes and event handlers (`onClick`, ...) are rejected.
  `style` accepts a string, not an object.
- **Expressions:** only the declarative expression subset accepted by template
  lowering is supported; arbitrary JavaScript calls in JSX positions are
  rejected with a diagnostic.

The final rendered output still runs through the same email sanitizer as HTML
templates: `data-insular-*` attributes and `<script>`/`<style>` elements are
stripped, and the boilerplate wrapper is applied when the template is not a full
document.

### Authoring types for editors

`insular email types --out .insular/email.d.ts` writes ambient declarations for
`@insular/email`, built-in components, `.html` component imports and JSX. Add
the file to your `tsconfig.json` include list (the site `tsconfig.json` created
by `insular check`/`build` already includes `.insular/**/*.d.ts`); add your
email TSX directory (for example `emails/**/*.tsx`) to `include` too. The same
text is available from the library through `insular_email::authoring_types`.
No npm package, `tsc`, or `node_modules` is required to render email templates;
editors use the declarations when present.

## Boilerplate wrapper

If your template is not already a full HTML document, `EmailTemplate::render`
wraps it in a minimal email boilerplate:

- XHTML 1.0 Transitional doctype
- `Content-Type` and viewport meta tags
- MSO conditional XML for Outlook
- `<body style="margin:0;padding:0;background-color:#ffffff;">` (from the
  `space.none` and `color.surface` tokens)

The `<title>` is taken from a `<title>` element in the template, the `title`
prop, or the `subject` prop, in that order. If none are present the title is
empty. The resolved title is escaped as text before insertion into `<title>`,
so a title containing markup cannot inject raw HTML; the rendered body remains
the only raw HTML path.

## What is removed

The renderer strips everything that is unsafe or irrelevant for email clients:

- `<script>` and `<style>` elements
- `data-insular-*` attributes (islands, salt, bridge, component stamps)
- `:island`, salt (`@click`, etc.), and bridge directives

## Scope and limitations

- TSX email templates and components are static server-rendered markup; there
  are no islands, salt/bridge bindings, client-side state or runtime assets.
- CSS is not inlined from stylesheets. Components must own their inline styles.
- No plain-text fallback is generated yet.
- No preview UI or Litmus-style client testing is included.