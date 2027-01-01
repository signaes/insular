# Build pipeline

This page walks through what happens when you run `insular build`.

The whole pipeline lives behind the `site` Cargo feature of the `insular`
crate, which is on by default (`default = ["macros", "site"]`); building the
crate with `default-features = false` leaves `ViewEngine`, `Template`, the
render metadata helpers (`view_engine::metadata_from_nodes` /
`metadata_from_html`), the `salt_assets` bundle helpers, and the `mrk`
re-exports.

## Overview

```mermaid
flowchart LR
    A[Load site] --> B[Index files]
    B --> C[Analyze templates]
    C --> D[Render pages]
    D --> E[Process assets]
    E --> F[Emit output]
```

## 1. Load site

`Site::load(root)` reads `insular.json` and validates:

- `out` is relative and inside the project root.
- `url_style` is `"pretty"` or `"file"`.
- `prop_check` is `"strict"` or `"lenient"`.
- `motion.styles` is `"stylesheet"` (default) or `"inline"`.
- Theme files exist.
- Aliases do not collide with HTML element names.

Validation collects every finding in one pass in deterministic key order and
reports them together, naming each offending key; an invalid key, alias, theme
entry, or field value does not hide the others.

## 2. Index files

The indexer discovers everything under the site root:

```mermaid
flowchart TB
    root[site root]
    root --> pages[pages/]
    root --> layouts[layouts/]
    root --> components[components/]
    root --> data[data/]
    root --> static[static/]
    root --> content[content/]

    pages --> page_html[*.html]
    pages --> page_tsx[*.tsx]
    pages --> page_json[*.json sidecars]
    layouts --> layout_html[*.html]
    layouts --> layout_tsx[*.tsx]
    components --> comp_html[*.html]
    components --> comp_tsx[*.tsx]
    components --> comp_dir[directory components]
    content --> md[*.md]
    content --> mdx[*.mdx]
    content --> collections[collection subdirs]
```

When both `<stem>.html` and `<stem>.tsx` exist under `pages/` or `layouts/`,
the `.html` file is indexed and a warning is printed to stderr; sidecars match
the chosen stem. `pages/**/*.tsx` and `layouts/**/*.tsx` are page and layout
sources, while only `components/**/*.tsx` are compiled component artifacts.

## 3. Analyze templates

For every page, layout, and component, the analyzer:

1. Parses HTML into an `mrk` node tree.
2. Resolves `<link rel="insular-import">` tags.
3. Checks for unknown directives.
4. Validates `:if` / `:else-if` / `:else` chains.
5. Collects `:each` bindings and slot usage.
6. Records island names and salt usage; declared island definitions also feed the build's island asset graph.

Markdown content pages under `content/` (`.md` and `.mdx`) go through the same
analysis after the markdown renderer (or the MDX lowerer) turns the body into
HTML: the analyzer sees that HTML, and
each diagnostic is mapped back to its markdown file and line. Imports, props,
slots, directives and code-literal handling are described in
[Components in markdown](./markdown.md).

### TSX pages and layouts

A `.tsx` page under `pages/` exports `definePage` from `@insular/runtime`; a
`.tsx` layout under `layouts/` exports `defineLayout`. The Rust-only TSX pass
validates the descriptor options and module boundary, lowers `render` to the
same Insular template the analyzer consumes, and prepends `<!doctype html>`
when the descriptor sets `document: true`.

```tsx
// pages/about.tsx
import { definePage } from "@insular/runtime";

export type Props = { title: string };

const render = ({ props }: { props: Props }) => <h1>{props.title}</h1>;

export const Page = definePage<Props>({
  defaults: { title: "About" },
  render,
});
```

```tsx
// layouts/base.tsx
import { defineLayout } from "@insular/runtime";

const render = () => (
  <html><body><header><slot name="header">Fallback</slot></header><main><slot></slot></main></body></html>
);

export const Base = defineLayout({ render });
```

- **Props and defaults:** `definePage` accepts a deterministic `defaults`
  object (evaluated by the same Rust evaluator as component state, including
  top-level constants and relative `.json` imports). Defaults sit at the lowest
  precedence below `site`, `data/*`, sidecars, and the injected `page` prop.
  `pages/<stem>.json` sidecars and dynamic `[param].tsx` sidecars work like
  their HTML counterparts; `page.path` keeps the `.tsx` source path while
  `page.url` and output paths follow the `.html` rules (`/about/`,
  `/about.html`, `404.html`).
- **Fragments and documents:** a page is a fragment by default. Rendering an
  `<html>` root without `document: true` reports a located diagnostic at the
  descriptor; `document: true` marks a full-document page, adds the doctype,
  and cannot be combined with a layout. Layouts may also set `document: true`
  for a doctype.
- **Slots:** a TSX layout uses `<slot>` and `<slot name="...">` with fallback
  children. Pages fill named layout slots with top-level
  `<template slot="name">` elements, matching HTML pages; pages without a
  layout and with named slot fillers get the same orphan-slot diagnostic.
- **Components, islands, and effects:** imported TSX/HTML/SVG/markdown
  components, `island="name"` islands, salt/bridge attributes, and `<Motion>`
  lower through the shared template pipeline. Pages and layouts themselves are
  stateless: `state`, `transitions`, `lifecycle`, and `events` are rejected
  with located `file:line:col` diagnostics; interactive state and effects live
  in `defineComponent` islands.
- **Precedence and artifacts:** `.html` wins over `.tsx` for the same page or
  layout stem with a stderr warning; sources that still map to the same output
  (for example `pages/same.tsx` and `content/same.md`) fail with a
  deterministic output-collision diagnostic before anything is written. TSX
  pages and layouts are never emitted under `out/tsx/`; only component TSX
  compiles there.
- **Integration:** `Site::check`, `Site::build`, `ViewEngine` with the `site`
  feature, the LSP, authoring types/`tsconfig.json`, and `insular test` (which
  tests components in a site containing TSX pages/layouts) all share the same
  lowering and diagnostics.

```mermaid
sequenceDiagram
    participant Site
    participant Analyzer
    participant Components

    Site->>Analyzer: template source
    Analyzer->>Components: resolve imports
    Components-->>Analyzer: component definitions
    Analyzer-->>Site: analyzed template + diagnostics
```

## 4. Render pages

Rendering happens in dependency order:

```mermaid
flowchart LR
    A[Merge props] --> B[Resolve components]
    B --> C[Evaluate directives]
    C --> D[Interpolate expressions]
    D --> E[Inject assets]
```

Props are merged bottom-up:

```mermaid
flowchart LR
    site --> data
    data --> sidecar
    sidecar --> page
```

Where:

- `site` comes from `insular.json`.
- `data/*` comes from JSON files in `data/`.
- `sidecar` is the page-specific `pages/<name>.json`.
- `page` is injected automatically with `path` and `url`.
- `definePage({ defaults })` sits below `site` at the lowest precedence.

For a markdown content page the frontmatter fills the sidecar layer together
with the optional `content/<name>.json` sidecar, and `page` also carries
`content` (the rendered body HTML) and `markdown` (the body source). A TSX
page or layout is selected the same way as `.html`; layouts may be either
format and a TSX layout is lowered before analysis.

## 5. Process assets

Static files and component siblings are hashed by content:

```mermaid
flowchart LR
    static[static/*] --> hash[SHA-256]
    css[components/**/*.css] --> hash
    js[components/**/*.js] --> hash
    hash --> manifest[asset manifest]
    manifest --> rewrite[rewrite URLs]
    rewrite --> dist[dist/<hash>.<ext>]
```

The manifest maps logical paths like `static/logo.png` to
`static/<hash>-logo.png`.

## 6. Emit output

The final `dist/` contains:

```
dist/
├── index.html
├── about/
│   └── index.html
├── static/
│   └── <hash>-logo.png
├── islands/
│   ├── counter.js
│   ├── counter.view.js
│   └── counter.css
├── tsx/                  # compiled components only (never pages/layouts)
│   ├── counter.js
│   ├── counter.html
│   └── components.json
└── salt-<hash>.js
```

## Error handling

If analysis or rendering fails, the build reports diagnostics with
`file:line:col` and writes **nothing** to `out`.
