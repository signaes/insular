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
- Theme files exist.
- Aliases do not collide with HTML element names.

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
    pages --> page_json[*.json sidecars]
    components --> comp_html[*.html]
    components --> comp_dir[directory components]
    content --> md[*.md]
    content --> collections[collection subdirs]
```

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

For a markdown content page the frontmatter fills the sidecar layer together
with the optional `content/<name>.json` sidecar, and `page` also carries
`content` (the rendered body HTML) and `markdown` (the body source).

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
└── salt-<hash>.js
```

## Error handling

If analysis or rendering fails, the build reports diagnostics with
`file:line:col` and writes **nothing** to `out`.
