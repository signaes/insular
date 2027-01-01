# ViewEngine

`ViewEngine` renders the same `.html` templates from inside a Rust program. It
is framework-neutral: it returns HTML strings or `Vec<mrk::Node>`, leaving HTTP
responses to the caller.

## Loading

```rust
use insular::ViewEngine;

let engine = ViewEngine::load(std::path::Path::new("my-site"))?;
```

`ViewEngine::load` reads `insular.json`, indexes pages/layouts/components, and
prepares the same analyzer used by the static-site builder.

## Rendering a page

```rust
use insular::Value;
use std::collections::BTreeMap;

let mut props = BTreeMap::new();
props.insert("title".to_string(), Value::from("About"));

let html = engine.render_page("about", &props, None)?;
```

The third argument controls the layout:

- `None` → use the default layout from `insular.json`.
- `Some(Some("base"))` → force the `base` layout.
- `Some(None)` → disable the layout.

### Motion styles in dynamic pages

`ViewEngine` reads `motion.styles` from `insular.json` (default
`"stylesheet"`). In stylesheet mode, page, content, and file rendering inject a
per-response `<style data-insular-motion-rules>` block from the rendered motion
elements, because a per-request host cannot precompute a static per-page CSS
asset; the block is placed first in `<head>` so author stylesheets can override
initial motion values. In `"inline"` mode, motion elements keep their inline
`style` declarations and no rule block is emitted. Component fragments returned
by `render` rely on the motion runtime applying initial declarations inline on
mount, so bridge/SSR swaps without a matching stylesheet rule start correctly.

## Rendering a component

```rust
let html = engine.render("card", &props)?;
```

This is useful for backend endpoints that return component fragments for salt
bridge requests.

## Metadata

Pages and components that use islands, salt, or motion also produce metadata:

```rust
let (html, meta) = engine.render_page_with_metadata("demo", &props, None)?;

for name in &meta.islands {
    let view_js = engine.island_view_js(name)?;
    let (css, js) = engine.island_assets(name);
}

if !meta.salt.is_empty() {
    let name = insular::salt_assets::bundle_name(&meta.salt); // salt-<hash>.js
    let bundle = engine.salt_bundle(&meta.salt);
    let html = insular::salt_assets::inject_salt_script(&html, &format!("/{name}"));
}

if !meta.motion.is_empty() {
    let name = insular::motion_assets::bundle_name(&meta.motion); // motion-<hash>.js
    let bundle = engine.motion_bundle(&meta.motion);
    let html = insular::motion_assets::inject_motion_script(&html, &format!("/{name}"));
}
```

`RenderMetadata::merge` unions every field, including the salt `bridge_links`
and `bridge_stream` flags and the motion feature set, so fragments can be
combined before serving a page.

### Metadata without `ViewEngine`

A rendering host that renders templates itself through `insular_core` (with its
own expression functions) can still derive the same metadata and client runtime
without the `site` feature:

```rust
let meta = insular::view_engine::metadata_from_nodes(&nodes);
// or, from rendered HTML:
let meta = insular::view_engine::metadata_from_html(&html);

let name = insular::salt_assets::bundle_name(&meta.salt);
let bundle = insular::salt_assets::generate_bundle(&meta.salt);
let nodes = insular::salt_assets::inject_salt_script_nodes(&nodes, &meta.salt, &format!("/{name}"));
```

`metadata_from_nodes`, `metadata_from_html`, `insular::salt_assets`, and
`insular::motion_assets` are available with `default-features = false`. They
call the same scanners and bundle generator as the static build, so
`bundle_name` and `generate_bundle` yield the exact `salt-<hash>.js` and
`motion-<hash>.js` files the build would write. An empty usage produces an
empty bundle and no script tag; node injection appends the
`<script type="module" src="...">` element at the end of the first `<body>` in
the tree (or at the end of the top-level nodes when there is no body), matching
`inject_salt_script` for HTML strings.

## Component registry and sibling assets

`ViewEngine::components()` exposes the discovered component registry keyed by
tag. Discovery recognises flat `.html` files and `.svg` files as components
(`components/arrow.svg` → `<arrow>`), including `.svg` files inside plain
subdirectories that are not directory components. When both `<name>.html` and
`<name>.svg` exist, the `.html` component wins and a warning is printed to
stderr. `.svg` component files are analyzed with the same SVG rules as the
static build (single `<svg>` root, SVG name casing, template syntax inside the
body).

Each entry records its optional CSS sibling and a `script` field of type
`SiblingJs`:

- `SiblingJs::TypeScript(path)` — a `.ts` sibling was found.
- `SiblingJs::JavaScript(path)` — a `.js` sibling was found.

Sibling resolution prefers `.ts` over `.js` for flat and directory components.
When both exist, `.ts` wins and a warning is printed to stderr. This matches
the static build.

`ViewEngine::component_assets(tag)` and `ViewEngine::island_assets(tag)` return
`ComponentAssets { css, js }` using the same resolution order. The `js` path is
the script source found next to the template; when it ends in `.ts` it is not
compiled JavaScript. A runtime host serving component scripts must compile
that TypeScript (or map the source path to the compiled `.js` asset produced by
the build) before sending it to the browser.

## Component fragments

When a request carries `X-Insular-Component: true`, a backend can return only
the component markup:

```mermaid
sequenceDiagram
    participant Browser
    participant Backend
    participant VE as ViewEngine

    Browser->>Backend: GET /card<br/>X-Insular-Component: true
    Backend->>VE: render("card", props)
    VE-->>Backend: fragment HTML
    Backend-->>Browser: 200 OK + fragment
```

This pairs with the `get.component(url, target?, swap?)` salt action:

```html
<button @click="get.component('/card', '.card-slot', 'innerHTML')">
  Load card
</button>
<div class="card-slot"></div>
```

## Props injection

`render_page` and `render_content` automatically inject the same props as a
static build:

```mermaid
flowchart LR
    A[site] --> E[merged props]
    B[data/*] --> E
    C[collections] --> E
    D[page/content sidecar] --> E
    E --> F[render]
```

This means a template written for `insular build` works unchanged when rendered
from a backend.

## Asset helpers

Inside templates you can use:

- `static(path)` → hashed URL for a `static/` file.
- `components(path)` → hashed URL for a `components/` file.
- `root(page)` → site URL for a page.

These helpers are resolved by the engine at render time. The same
`components('...')` path helper is also understood in an import:
`<link rel="insular-import" href="{{ components('card/card.html') }}">`
resolves against the site's `components/` directory (or an alias) at analysis
time, independent of the importing file's location.
