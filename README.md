# insular

An HTML component library for Rust.

- v0.1: static-site generator over `.html` pages, layouts, and components.
- 0.2: typed Rust builders compiled from the same templates.

## Quick start

Install the CLI from this repository. The `server` feature enables the
`dev` and `gallery` commands; without it you get `new`, `check`, `build`, and
`test`.

```sh
# Full CLI with dev server and component gallery
cargo install --path crates/insular-cli --features server

# Lightweight CLI without server dependencies
cargo install --path crates/insular-cli
```

Create a new site and start the dev server:

```sh
insular new my-site
cd my-site
insular dev
```

Open `http://127.0.0.1:4000` in your browser. Edit `pages/index.html` and the
page will reload automatically.

## The commands

- `insular new <dir>` — scaffold a new site.
- `insular check [dir]` — validate a site or a tree of components.
- `insular build [dir] [--out <dir>] [--no-clean]` — build a static site.
- `insular dev [dir] [--port <port>] [--open]` — build, serve, and watch for
  changes with live reload (requires the `server` feature).
- `insular gallery [components-dir] [--port <port>] [--open]` — serve a gallery
  of standalone components with optional `.preview.json` props and named
  variants (requires the `server` feature).
- `insular test [components-dir] [--update]` — run snapshot tests for
  components, comparing rendered HTML and optional JS view output to committed
  `.snapshot.{html,js}` files.

## Site structure

A site is a directory with this layout:

```
my-site/
├── insular.json          # optional config
├── pages/                # one .html per page
│   ├── index.html
│   └── about.html
├── layouts/              # optional layout wrappers
│   └── base.html
├── components/           # reusable components, imported by relative path
│   └── card.html
├── data/                 # JSON files exposed as props
│   └── nav.json
└── static/               # copied verbatim into the output
    └── style.css
```

Only `pages/` is required. `insular.json` and every other directory are
optional.

### `insular.json`

```json
{
  "site": { "title": "My Site" },
  "out": "dist",
  "layout": "base",
  "url_style": "pretty",
  "prop_check": "strict"
}
```

| Key | Default | Meaning |
|---|---|---|
| `site` | `{}` | Injected as the `site` prop on every page. |
| `out` | `"dist"` | Output directory, relative to the site root. |
| `layout` | `null` | Default layout name for pages. |
| `url_style` | `"pretty"` | `"pretty"` (`/about/`) or `"file"` (`/about.html`). |
| `prop_check` | `"strict"` | `"strict"` reports unknown page props; `"lenient"` does not. |

### Pages, sidecars, and data

- `pages/index.html` becomes a page.
- `pages/index.json` is the optional sidecar with page-specific props.
- `data/nav.json` is exposed as the `nav` prop on every page and layout.
- Props are merged: `site` < `data/*` < sidecar < injected `page`.

The `page` prop is `{ "path": "pages/about.html", "url": "/about/" }`.

## Authoring components

Components are plain `.html` files. Their file stem becomes the tag name.
`components/user-card.html` is used as `<user-card>`.

### Imports

A component must be imported before it can be used:

```html
<link rel="insular-import" href="../components/greeting.html">

<greeting name="Insular"></greeting>
```

Imports are file-scoped and non-transitive. Only explicitly imported stems are
components; everything else is literal HTML.

### Props

Attributes on a component tag become props:

```html
<greeting name="Insular Greeting" active></greeting>
```

Inside `components/greeting.html`:

```html
<div>{{ name }}</div>
<div :if="active">Active</div>
```

- `name="Insular Greeting"` → string prop `name`.
- `active` (bare) → boolean prop `active` with value `true`.
- `count="{{ n }}"` → passes the value of `n` without stringifying.
- `my-prop="x"` → prop `my_prop` (kebab-case becomes snake_case).

### Slots

Children of a component tag fill its default `<slot>`:

`components/greeting.html`:
```html
<p>
  {{ compliment }} from Insular!
  <slot></slot>
</p>
```

`pages/index.html`:
```html
<greeting compliment="Olá">
  <em>Child</em>
</greeting>
```

Output:
```html
<p>
  Olá from Insular!
  <em>Child</em>
</p>
```

Named slots use `<template slot="name">` in the caller and
`<slot name="name">` in the component:

```html
<greeting compliment="Olá">
  <em>Child</em>

  <template slot="aside">
    <strong>Named aside content</strong>
  </template>
</greeting>
```

```html
<p>
  {{ compliment }} from Insular!
  <slot></slot>
</p>
<aside>
  <slot name="aside">Default aside</slot>
</aside>
```

### Directives

Directive attributes are consumed at compile time and never appear in output.

| Directive | Example | Meaning |
|---|---|---|
| `:if` | `<div :if="show">…</div>` | Renders only when the expression is truthy. |
| `:else-if` | `<div :else-if="other">…</div>` | Continues an `:if` chain. |
| `:else` | `<div :else>…</div>` | Renders when the chain did not. |
| `:each` | `<li :each="item in items">{{ item }}</li>` | Repeats the element per list item. |
| `:text` | `<span :text="user.name"></span>` | Replaces children with the escaped string. |
| `:html` | `<div :html="trusted"></div>` | Replaces children with raw HTML. |
| `:island` | `<card :island="user-card">` | Stamps `data-insular-island` and `data-insular-props` for future JS hydration. |

`:each` also supports an index: `:each="(item, i) in items"`.

### Interpolation

Use `{{ expression }}` in text nodes and attribute values:

```html
<h1>{{ title }}</h1>
<a href="/users/{{ user.id }}">Profile</a>
```

Values are HTML-escaped by default. Use `:html` for raw output.

### Layouts

A layout wraps a page. The page's content fills the layout's default slot:

`layouts/base.html`:
```html
<!DOCTYPE html>
<html lang="en">
  <head>
    <title>{{ title }}</title>
  </head>
  <body>
    <slot></slot>
  </body>
</html>
```

Set the default layout in `insular.json` or per-page via the sidecar:

```json
{ "title": "About", "layout": "base" }
```

A full-document page (`<!DOCTYPE html>`) cannot use a layout.

## Expressions

The expression language is intentionally small:

```
literal | path | !expr | expr && expr | expr || expr
| expr == expr | expr != expr | expr < expr | …
| expr ?? expr
```

- Literals: strings, numbers, `true`, `false`, `null`.
- Paths: `user.name`, `items.0.label`.
- `??` returns the right side when the left is `null`.
- Missing paths evaluate to `null` instead of erroring.

## Using as a Rust library

`insular-core` and `insular` have no third-party dependencies and can be used
from other Rust projects:

```toml
[dependencies]
insular = { path = "path/to/crates/insular" }
```

```rust
use insular::{Site, BuildOptions};

let site = Site::load(std::path::Path::new("my-site"))?;
site.build(&BuildOptions { out: None, clean: true })?;
```

## Worked example

The `examples/site` directory is a complete Insular site. It uses a layout,
shared `data/nav.json`, components, slots, props, and the `:each` and
`:island` directives.

Build it:

```sh
insular build examples/site
```

The output lands in `examples/site/dist`:

```
dist/
├── about/
│   └── index.html
├── index.html
└── style.css
```

Key files:

- `insular.json` — site config.
- `pages/index.html` — page that imports `<card>` and loops over `users`.
- `layouts/base.html` — layout with `<slot>` for the page body and a named
  `<slot name="aside">`.
- `components/card.html` — component with default and named slots.
- `static/style.css` — copied verbatim into `dist/`.

## Repository structure

- `crates/insular-core` — `Value`, analyzer, and interpreter.
- `crates/insular` — facade and site model.
- `crates/insular-cli` — `insular` binary.

## License

MIT
