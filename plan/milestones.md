## 10. Milestones and tickets

> **Historical archive:** active work, acceptance criteria and done evidence
> live in the trailchart board (`trailchart/insular/`). This file preserves the
> original M0–M24 milestone and ticket plan and is not updated for new work.


Each ticket is a checkpoint. Do not start the next milestone until the previous one's acceptance tests pass.

### M0 — Shared parser

Status: **done** (2026-11-04). `mrk-html` 0.1.0 lives at `../mrk-html` with 45 integration tests, 10 unit tests, and 1 doctest; `mrk-pdf` is a thin adapter and its corpus goldens are unchanged.

| Ticket | Work | Acceptance |
|---|---|---|
| T0.1 | Create `mrk-html` from `mrk-pdf/src/html.rs`; add spans, fragment/document parsing, comment/doctype nodes, preserved script content, directive-friendly attribute names | Ported parser tests pass; span table tests pass; no third-party deps (`mrk` only); `#![forbid(unsafe_code)]` |
| T0.2 | Migrate `mrk-pdf` to `mrk-html`; delete the vendored tokenizer | `cargo test -p mrk-pdf --all-features` and `--no-default-features` pass; corpus golden output unchanged |

### M1 — Core model and interpreter

| Ticket | Work | Acceptance |
|---|---|---|
| T1.1 | Convert the repo to a workspace with `crates/insular-core`, `crates/insular`, `crates/insular-cli`; add LICENSE-MIT, README, rust-toolchain, CI | `cargo test --workspace` runs; clippy/fmt clean; `insular-core` and `insular` have zero third-party deps | Done |
| T1.2 | `Value`, `Props`, `Slots`, `Diagnostic`, `TemplateError`, conversions (`TryFrom<u64>/<usize>`, no `From<usize>`), `value!`, zero-dep JSON encode/decode | Table-driven conversion and JSON tests pass, including JSON round-trips and `u64` overflow | Done |
| T1.3 | Expression lexer/parser/evaluator | Table per operator family; precedence, truthiness, equality, paths, `??`, malformed inputs | Done |
| T1.4 | Template analyzer: imports (`<link rel="insular-import">`), tag classification, directives, slots, scopes, forwarding, islands, reserved names | Analyzer fixture table passes; every error class in §9.1–§9.7 has a test | Done |
| T1.5 | Interpreter renderer producing `Vec<mrk::Node>` + `String` | Golden fixtures pass for every directive and composition case; whitespace matches the source | Done |
| T1.6 | `Template` public API (`parse`, `parse_file`, `nodes`, `render`, `props`) and `TemplateError` | §5.4 API compiles; parse-time import resolution and `origin` handling tested | Done |

### M2 — Site model (`insular::Site`)

Status: **done** (2026-11-04).

| Ticket | Work | Acceptance |
|---|---|---|
| T2.1 | `insular.json` parsing: defaults, unknown-key errors, `out` validation, enum fields | §7.2 table passes; every invalid config has a test | Done |
| T2.2 | Site indexing: pages, sidecars, `data/`, layouts, `static/`; dotfile and symlink rules; orphan sidecars | §7.1 and §7.3 acceptance rows pass | Done |
| T2.3 | Prop merge and checking: `site` < data < sidecar < `page`; reserved names; strict/lenient | §7.3, §7.4, §7.7 and the strict-mode rows in §9.8 pass | Done |
| T2.4 | Layout selection and rendering, including sidecar override, full-document rejection, named-slot filling | §7.5 and the layout rows in §9.8 pass | Done |
| T2.5 | URL mapping (pretty/file), `404.html` special case, output collisions, static copy | §7.6 and the mapping rows in §9.8 pass | Done |
| T2.6 | `Site::check`, `Site::build`, clean safety, analysis-before-write, reproducible sorted traversal | §7.8 and §9.8 pass; two builds byte-identical; a failed analysis writes nothing | Done |

### M3 — CLI

| Ticket | Work | Acceptance | Status |
|---|---|---|---|
| T3.1 | `insular check [dir]`: site vs component-tree auto-detect, rustc-style diagnostics, exit codes | §9.8 check rows pass; CLI integration tests | Done |
| T3.2 | `insular build [dir] [--out] [--no-clean]` | Builds `examples/site`; tempdir tests; exit codes | Done |
| T3.3 | `insular new <dir>` site scaffold | Scaffold builds with no edits | Done |
| T3.4 | `insular dev`: build + serve + watch + SSE reload + error overlay | Editing a page rebuilds and reloads; error overlay keeps the last good page | Done |
| T3.5 | `insular gallery [components-dir]`: gallery, raw source, `*.preview.json`, named variants, SSE | Routes and preview-prop tests pass | Done |
| T3.6 | `scripts/check.sh`, pre-commit hook, CI | The script passes on a clean tree and fails on a broken one | Done |
| T3.7 | `insular gallery [components-dir]`: enhanced gallery, variants, grouped index, SSE | Unit tests and `examples/gallery` render correctly | Done |
| T3.8 | Directory components: `components/<name>/<name>.html` layout, CSS served by gallery, `insular check` walks directory components | Flat and directory components both render in gallery; CSS appears in preview; check covers directory templates | Done |
| T3.9 | Component snapshot testing: `insular test [components-dir]` renders fixtures through the interpreter and JS view codegen, compares to `.snapshot.{html,js}` files, supports `--update` | Every fixture in `examples/gallery` passes; missing/mismatching snapshots report `file:line:col`-style diagnostics; `--update` regenerates baselines | Done |

### M4 — Docs and release

| Ticket | Work | Acceptance | Status |
|---|---|---|---|
| T4.1 | README with the worked site and the five commands | Reader can go from zero to `insular dev` | Done |
| T4.2 | `examples/site` checked into the repo | Builds to the expected tree; used by integration tests | Done |
| T4.3 | Rustdoc, doctests, `#![deny(missing_docs)]` across all crates | `cargo doc --workspace --no-deps` with `-D warnings` | Done |
| T4.4 | Publish `mrk-html` 0.1.0, then `insular-core`, then `insular`; `insular-cli` stays unpublished; MSRV CI | `cargo publish --dry-run` clean for each published crate; MSRV job green | Paused |

### 0.2 roadmap

| Milestone | Scope | Status |
|---|---|---|
| M5 — Codegen | `insular-macros` crate, `components!` macro, builder types, inferred setters, slots, forwarding, `include_str!` tracking | Done |
| M6 — Parity | `from_parts` harness, interpreter/codegen parity across every fixture, `examples/app` | Done |
| M7 — Release | `insular` 0.2 with optional `macros` feature; publish `insular-macros` | Not started |
| M8.1 — JS runtime | `@insular/runtime` package: mount, update, view, events, tasks, listeners | Done |
| M8.2 — Static-shell view codegen | Rust codegen that emits a static `view(model, send)` ESM module from a component template | Done |
| M8.3 — Directive-aware view codegen | `:if`, `:else-if`/`:else`, `:each`, `:html`, `{{ }}` in generated views | Done |
| M8.4 — Island asset pipeline | Build emits `out/islands/<name>.{view.js,js,css}` and injects `<link>`/`<script>` tags for pages that use `:island="<name>"` | Done |
| M8.5 — Salt interactivity layer | Lightweight client-only interactivity (`@event` bindings, tree-shaken `out/salt.js`, size budget, build snapshots) | Done |
| M10 — Design-system theming | CSS-variable token convention, `theme` config, gallery theme switcher, white-label component workflow | Done |
| M11 — Nested component directories and aliasing | `alias` attribute, `aliases` map in `insular.json`, path-preserving asset output, tag collision detection | Done |
| M12 — Deterministic CLI surface | `--json` output, `--dry-run`, `insular status`, `--verify` for tests, consistent directory defaults | Done |
| M13 — Developer experience | SSE live reload in `insular dev`; `insular health` project diagnostic command | Done |

### M9 — CLI improvements

Status: **done**.

| Ticket | Work | Acceptance |
|---|---|---|
| [x] T9.1 | `insular component clone <url-or-path> [--dir <components-dir>]` — vendor a component and keep its TypeScript source (if any) instead of the compiled JavaScript | Cloned component is writable; `.ts` siblings are preserved when the source ships them; no hash verification; no lock-file entry; fails if `components/<name>/` already exists |
| [x] T9.2 | `insular test` polish — fixture discovery, snapshot auto-creation, diagnostics, and `--update` behavior documented and hardened | §9.14 acceptance rows pass; missing snapshots are created on first run; stale snapshots show a line-by-line diff |

### M10 — Design-system theming

Status: **done** (2026-11-07).

| Ticket | Work | Acceptance |
|---|---|---|
| [x] T10.1 | `theme` field in `insular.json` — array of CSS file paths that are auto-linked into every page | §9.17 theme-linking rows pass; missing files produce a diagnostic | Done |
| [x] T10.2 | Component token convention — `insular component generate` emits CSS that references `var(--<component>-<property>, var(--<semantic>-<token>))` fallbacks | Generated components render correctly with and without site theme overrides | Done |
| [x] T10.3 | Gallery theme switcher — discover CSS files in `themes/` and add a toolbar that sets `data-theme`/`data-brand` and reloads the preview | §9.17 gallery theme rows pass | Done |
| [x] T10.4 | Document white-labeling workflow: site theme files, component token conventions, and sharing components across brands | README section exists and the worked example uses CSS variables | Done |

### M11 — Nested component directories and aliasing

Status: **done**.

| Ticket | Work | Acceptance |
|---|---|---|
| [x] T11.1 | Path-preserving asset output for nested flat and directory components | §9.18 asset rows pass; no output collisions for same-named components in different directories |
| [x] T11.2 | `as` attribute on `<link rel="insular-import">` | §9.18 per-import alias rows pass |
| [x] T11.3 | Global `aliases` map in `insular.json` | §9.18 global alias rows pass; alias keys validated against HTML element and reserved names |
| [x] T11.4 | Tag collision detection | Duplicate tags produce a `file:line:col` diagnostic |
| [x] T11.5 | Update `examples/gallery` and e2e tests for nested components | Gallery renders and tests pass with nested/aliased components |

### M12 — Deterministic CLI surface

Status: **done**.

| Ticket | Work | Acceptance |
|---|---|---|
| [x] T12.1 | `--json` output for every command that reports state (`check`, `build`, `test`, `gallery`, `component add`/`package`/`generate`/`clone`) | Each command emits a documented JSON schema on stdout; errors go to stderr as JSON when `--json` is passed |
| [x] T12.2 | `--dry-run` for mutating commands (`build`, `package`, `add`, `clone`, `component generate`) | No files are written; stdout/JSON describes the intended changes |
| [x] T12.3 | `insular status [--json]` | Reports project root, components, aliases, themes, lock entries, and pending snapshot baselines |
| [x] T12.4 | `--verify` for `insular test` | Fails if any snapshot is missing, preventing silent acceptance of new baselines in CI |
| [x] T12.5 | Consistent directory argument defaults | All commands document their default directory; the default is printed/JSONed on every run |

### M13 — Developer experience

Status: **done**.

| Ticket | Work | Acceptance |
|---|---|---|
| [x] T13.1 | SSE live reload in `insular dev` | File changes trigger a rebuild; browser receives a `reload` event over SSE and refreshes; only active in dev mode; no production build impact |
| [x] T13.2 | `insular health` project diagnostic command | Reports project structure, component parse/resolve status, snapshot status, lock consistency, and build readiness; exits non-zero on problems; supports `--json` |

### M14 — Component lifecycle updates

Status: **done**.

| Ticket | Work | Acceptance | Status |
|---|---|---|---|
| [x] T14.1 | `insular component update <path> [--version]` — update an added component to the remote default or a pinned version, with hash verification, local-modification guard, and `--force` | §9.20 update rows pass | Done |
| [x] T14.2 | `insular component update --all` — plan and confirm updates for every installed component | §9.20 `--all` row passes | Done |
| [x] T14.3 | `insular component downgrade <path> --version` — explicit downgrade with target < current enforcement | §9.20 downgrade rows pass | Done |

The analyzer and interpreter built in M1 are the foundation of M5; codegen must not duplicate them. Nothing in M0–M4 may add a dependency or a syntax that 0.2 would have to break.

### M15 — Static-site enhancements

Status: **done**.

| Ticket | Work | Acceptance |
|---|---|---|
| T15.1 | Dynamic file-based routes: `pages/<path>/[param].html` with a JSON sidecar that drives page generation | §9.21 dynamic-route rows pass; every required sidecar validation has a diagnostic test |
| T15.2 | Data collections: `collections/<name>/<record>.json` exposed as `collections.<name>` in templates | §9.24 collection rows pass; records sort by filename; malformed records produce diagnostics |
| T15.3 | Sitemap and robots generation: `dist/sitemap.xml` and `dist/robots.txt` from `site.url` and `site.sitemap.exclude` | §9.22 sitemap rows pass; missing `site.url` skips generation with a warning |
| T15.4 | Content-hashed static assets: hash `static/` files, rewrite references in HTML/component CSS/JS, emit `dist/assets.json`; add `static()`, `components()`, and `root()` path helpers | §9.23 asset-hashing rows pass; two identical builds produce identical hashes and manifest; path helpers resolve to correct output URLs |

### M16 — Markdown content pages

Status: **done** (2026-11-07).

| Ticket | Work | Acceptance |
|---|---|---|
| T16.1 | Markdown indexing: discover `.md` files under `content/`, parse YAML frontmatter, and produce render tasks alongside `pages/` | §9.25 indexing rows pass; malformed frontmatter produces a `file:line:col` diagnostic | Done |
| T16.2 | Markdown-to-HTML rendering: CommonMark + tables + strikethrough + tasklists via `pulldown-cmark`; preserve raw HTML blocks; expose `page.content` (HTML) and `page.markdown` (raw body) | §9.25 rendering rows pass; raw HTML blocks are not escaped | Done |
| T16.3 | Layout selection for content pages: frontmatter `layout`, then `insular.json` default, then JSON sidecar override; `layout: null` opts out | §9.25 layout rows pass | Done |
| T16.4 | Asset references in markdown: rewrite `static(...)` expressions and plain relative paths that resolve inside `static/` through the asset manifest | §9.25 asset rows pass; missing files produce diagnostics | Done |
| T16.5 | Auto-collections from `content/` directories: each immediate subdirectory becomes a collection of its markdown pages | §9.25 collection rows pass; records sorted by filename | Done |
| T16.6 | Optional `.md` output: when `markdown_output: true`, emit a `.md` sibling for every rendered page (markdown body for `.md` sources, best-effort HTML-to-markdown for `.html` sources) | §9.25 markdown-output rows pass | Done |
| T16.7 | Update `insular check`, `insular dev`, and `insular new` scaffolds to include `content/` | `insular check` validates markdown; `insular dev` rebuilds on markdown edits; `insular new` creates a sample `content/` page | Done |

### M17 — Path 2: Rust backend integration

Status: **done** (2026-11-07).

Path 2 is the second product surface of `insular`: a library API that lets any Rust application render the same `.html` components at request time, without the static-site scaffolding (`pages/`, `layouts/`, `content/`, `static/`). It is intended for servers (Axum, Actix, etc.), CLIs, PDF pipelines, and any other Rust context where a view needs to be produced dynamically.

#### Scope ON for Path 2

| Area | Included |
|---|---|
| Component loading | Load components from a directory tree (`components/` by default) with the same flat/directory/versioned conventions as Path 1 |
| Page loading | Load `pages/` templates and render them as views, with a props bag supplied at request time |
| Layout support | Path-2 page rendering respects `layouts/` and the same layout-selection rules as Path 1 (config default, explicit override, `null` to opt out) |
| Rendering | Render a component by tag/name, a page by path/name, or an arbitrary template file, returning `String` HTML or `Vec<mrk::Node>` |
| Props | Pass an untyped `Value`/`Props` bag; support the same expression language as Path 1 |
| Imports | `<link rel="insular-import" href="...">` inside templates resolves relative to the template file or against configured aliases |
| Assets (metadata) | Expose each component's CSS/JS sibling paths so the server can build its own `<head>` / response |
| Islands/salt metadata | Expose which island/view modules and salt features a rendered fragment requires |
| Framework neutrality | No framework-specific response types (`axum::IntoResponse`, etc.) |

#### Scope OFF for Path 2

| Area | Excluded |
|---|---|
| Static site generation | Already Path 1 / `Site` |
| Page sidecars | Props are supplied by the caller; `pages/<stem>.json` is ignored in Path 2 |
| Dynamic routes | The backend framework owns routing; Path 2 renders one page per call |
| Asset pipeline | No hashing, bundling, or serving of CSS/JS; the backend decides how to serve assets |
| Dev server / live reload | Already in `insular dev` / `insular gallery` |
| HTTP request/response helpers | No request context injection, form parsing, or session binding in `insular` |

#### Proposed API shape

```rust
use insular::{ComponentLibrary, Props, Value};

let lib = ComponentLibrary::load("./")?; // loads components/, pages/, layouts/ if present
let props = Props::from(Value::from_json(r#"{"title":"Hi"}"#)?);

// Component fragment as HTML string
let html: String = lib.render("card", &props)?;

// Component fragment as mrk nodes
let nodes = lib.render_nodes("card", &props)?;

// Page as a view (respects layouts/ and injects page.url/page.path metadata)
let html = lib.render_page("about", &props)?;

// Render an arbitrary template file
let html = lib.render_file("./views/email.html", &props)?;
```

#### Open decisions

| # | Question | Options | Recommendation |
|---|---|---|---|
| D1 | Entry-point type name | `ComponentLibrary`, `ViewEngine`, `Renderer`, extend `Site` | `ViewEngine` now that pages are also first-class views |
| D2 | Component lookup | By tag name (requires a registry) or by file path | By tag name for ergonomics; `render_file` for one-offs |
| D3 | Asset exposure | Return raw paths, pre-built `<link>`/`<script>` strings, or a struct | Struct with helper methods (`to_link_tags()`, `to_script_tags()`) |
| D4 | Islands/salt in backend responses | Auto-stamp required runtime metadata, or leave to caller | Expose metadata; caller decides whether to hydrate |
| D5 | Aliases | Reuse `insular.json` aliases or accept aliases in the loader | Accept both: `ViewEngine::load(root)` reads `insular.json` if present; `ViewEngine::builder()` allows overrides |
| D6 | Page lookup | By logical path (`about`), by file path (`pages/about.html`), or both | By logical path; `render_page_file` for one-offs |
| D7 | Layout override for pages | Via a prop key, an explicit parameter, or only config default | Explicit `layout: Option<&str>` parameter on `render_page`; `None` uses config default |

#### Tickets

| Ticket | Work | Acceptance | Status |
|---|---|---|---|
| T17.1 | `ViewEngine` loader: index `components/` (flat, directory, nested, versioned) and build a tag → `ComponentDef` registry | Existing component discovery tests pass against the new registry | Done |
| T17.2 | `ViewEngine::render(tag, props)` → `String` and `render_nodes(tag, props)` → `Vec<mrk::Node>` | Renders a simple imported component with props; diagnostics carry `file:line:col` | Done |
| T17.3 | `ViewEngine::render_file(path, props)` for one-off templates | Renders a template that uses `<link rel="insular-import">` resolved relative to the file | Done |
| T17.4 | Asset metadata API: list CSS/JS siblings for a component | A backend can construct a complete HTML document around a fragment | Done |
| T17.5 | `ViewEngine::render_page(name, props, layout)` with `layouts/` support | Renders a page through the configured layout; missing layout is an error; full-document pages refuse layouts | Done |
| T17.6 | Integration example: `examples/backend-axum/` showing a minimal Axum app that renders an insular page per route | Builds and runs with `cargo run`; routes return full HTML documents with linked assets | Done |

### M18 — ViewEngine markdown/collections support

Status: **done** (2026-11-07).

Path 2 already supports HTML pages and components. M18 extends `ViewEngine` so a backend can also render markdown content pages and consume the same `collections` and `content` data that the static-site builder produces.

#### Scope ON for M18

| Area | Included |
|---|---|
| Collections | `ViewEngine` indexes `collections/` and `content/` and exposes them as the `collections` prop, identical to `Site` |
| HTML page collections | `render_page` injects `collections` into the props bag |
| Markdown content pages | New `render_content(name, props, layout)` method reads `content/<name>.md`, parses frontmatter, and renders through a layout |
| Content props | Injected `page` prop carries `path`, `url`, `content` (rendered HTML), and `markdown` (raw body) |
| Sidecars | `content/<name>.json` is merged into the props for a content page, same precedence as static-site markdown pages |
| Layout selection | Same rules as `render_page`: `None` uses config default, `Some(Some(name))` forces a layout, `Some(None)` opts out |

#### Scope OFF for M18

| Area | Excluded |
|---|---|
| Asset URL rewriting in markdown | URLs in markdown bodies are emitted as-is; no `static()`/`components()` rewriting |
| Dynamic routes | Backend owns routing; `render_content` renders one content page per call |
| Markdown output generation | Only HTML rendering from markdown; no companion `.md` output |

#### API additions

```rust
// Render a markdown content page by logical name.
let html = engine.render_content("blog/hello", &props, None)?;

// Render to mrk nodes.
let nodes = engine.render_content_nodes("blog/hello", &props, None)?;
```

`render_page` continues to work for `pages/*.html` and now also injects `collections`.

#### Tickets

| Ticket | Work | Acceptance | Status |
|---|---|---|---|
| T18.1 | Index `collections/` and `content/` in `ViewEngine::load` | `ViewEngine` stores parsed collections and content entries | Done |
| T18.2 | Inject `collections` (and `data/`) into `render_page` props | A page template can use `{{ collections.blog[0].title }}` and `{{ nav.from }}` | Done |
| T18.3 | Add `render_content` and `render_content_nodes` | `content/blog/hello.md` renders through a layout with `<slot></slot>` receiving the body | Done |
| T18.4 | Content sidecar support | `content/blog/hello.json` is merged into content page props | Done |
| T18.5 | Tests and docs | New unit tests in `view_engine.rs`; README updated | Done |

#### Notes for the next milestone (islands/salt in dynamic responses)

For salt `get`/`request` actions against a backend endpoint, consider adding a directive or helper so the request can ask for a **partial** (a component fragment or a page slot) instead of the full page HTML. This lets an endpoint reuse the same view for both full-page and htmx-style partial responses.

### M19 — Islands/salt in dynamic backend responses

Status: **done**.

M19 extends Path 2 so a backend can render pages and components that use islands and salt, know exactly which client assets are required, and serve them. It also seeds the component-fragment convention used by salt bridge actions.

#### Scope ON for M19

| Area | Included |
|---|---|
| Metadata | `ViewEngine` returns `RenderMetadata` (island names + salt usage) alongside rendered HTML/nodes |
| Asset helpers | `island_view_js(name)`, `island_assets(name)`, and `salt_bundle(usage)` on `ViewEngine` |
| Tag injection | Document use of `island_assets::inject_island_assets` and `salt_assets::inject_salt_script` in backends |
| Partial convention | `X-Insular-Component` header; backend example returns a component fragment instead of a full page when the header is present |
| Example | `examples/backend-axum` serves island runtime modules, generated view modules, sibling assets, and a component-fragment endpoint |

#### Scope OFF for M19

| Area | Excluded |
|---|---|
| Built-in HTTP server | `insular` crate stays framework-neutral; asset serving lives in the backend example |
| Framework responses | No `axum::IntoResponse` or similar in `insular` |
| Asset hashing | Backends serve assets by island name; hashing is a future optimization |

#### API additions

```rust
use insular::{RenderMetadata, SaltUsage, ViewEngine};

let engine = ViewEngine::load("./")?;
let (html, meta) = engine.render_page_with_metadata("index", &props, None)?;

// Serve these from the backend:
//   /islands/{name}.view.js   -> engine.island_view_js(name)
//   /islands/{name}.css       -> engine.island_assets(name).css
//   /islands/{name}.js        -> engine.island_assets(name).js
//   /islands/runtime.js       -> island_assets::RUNTIME_MODULES
//   /salt/{hash}              -> engine.salt_bundle(&meta.salt)
```

For component fragments, a salt bridge request sends `X-Insular-Component: true`; the backend endpoint returns `engine.render("card", &props)?` instead of a full page. Use `get.component(url, target?, swap?)` as a shortcut.

#### Tickets

| Ticket | Work | Acceptance | Status |
|---|---|---|---|
| T19.1 | Add `RenderMetadata` and `render_*_with_metadata` methods | `render_page_with_metadata` returns HTML plus island names and salt usage | Done |
| T19.2 | Add `island_view_js`, `island_assets`, and `salt_bundle` helpers | Backend can generate every asset referenced by `RenderMetadata` | Done |
| T19.3 | Update `examples/backend-axum` to serve island/salt assets and a component-fragment endpoint | `curl -H "X-Insular-Component: true" http://localhost:3000/card` returns a fragment | Done |
| T19.4 | Tests and docs | Unit tests for metadata; README/PLAN.md updated | Done |

### M20 — Bridge, transitions, images, and diagnostic snippets

Status: **done**.

M20 adds four client-side features and one CLI quality-of-life feature. `bridge-links` turns ordinary links and forms into bridge-powered navigation. `view-transitions` wraps bridge swaps in `document.startViewTransition()` when available. `bridge-stream` pushes fragment updates from the server over SSE. `images` processes `assets/images/` into responsive, optionally modern-format variants. Diagnostic snippets print the offending source lines with every `file:line:col` error.

#### Scope ON for M20

| Area | Included |
|---|---|
| `bridge-links` | Opt-in `:bridge` directive on `<a>` and `<form>`; bridge fetch + swap; optional global intercept mode |
| `view-transitions` | Wrap bridge swaps in `document.startViewTransition()` when supported; graceful fallback |
| `bridge-stream` | `EventSource`-based SSE endpoint that dispatches `insular:render` fragments to selectors |
| `images` | `assets/images/` source; resize to configured widths; emit JPEG/PNG variants plus opt-in WebP/AVIF; `asset()` helper |
| Diagnostics | CLI prints the offending source lines, line numbers, and a caret under the error column |

#### Scope OFF for M20

| Area | Excluded |
|---|---|
| Global bridge-links by default | Global intercept is opt-in via config or body attribute, not the default |
| AVIF by default | AVIF/WebP generation is opt-in per site because of build-time cost |
| Image art direction | No `<picture>` element generation; only `srcset` width/format descriptors |
| Runtime image lazy-loading | No `loading="lazy"` injection; authors control that |

#### API / authoring additions

```html
<!-- Opt-in bridge link -->
<a :bridge href="/about">About</a>

<!-- Opt-in bridge form -->
<form :bridge action="/search" method="get">
  <input name="q" />
</form>

<!-- Image referenced via helper; build rewrites to hashed, srcset-enabled output -->
<img src="{{ asset('images/hero.jpg') }}" alt="Hero" />
```

```json
// insular.json
{
  "site": { "title": "Example" },
  "images": {
    "widths": [400, 800, 1200],
    "formats": ["webp", "avif"]
  }
}
```

#### Tickets

| Ticket | Work | Acceptance | Status |
|---|---|---|---|
| T20.1 | `bridge-links` module and `:bridge` directive | `<a :bridge>` and `<form :bridge>` fetch and swap without a full reload | Done |
| T20.2 | `view-transitions` wrapper | Bridge swaps use `document.startViewTransition()` when available | Done |
| T20.3 | `bridge-stream` SSE client | `EventSource` connection dispatches `insular:render` events to target selectors | Done |
| T20.4 | `images` build pipeline | `assets/images/` files produce hashed variants in `dist/static/images/` and `asset()` resolves them | Done |
| T20.5 | CLI diagnostic snippets | Every error shows the source lines and a caret at the reported column | Done |

---

### M21 — Shell completions and Language Server

Status: **T21.1–T21.6 done**.

M21 adds two editor/CLI quality-of-life features. Shell completions let users generate completion scripts for common shells from the existing `clap` command tree. The Language Server provides IDE support for insular templates using the same analyzer that powers the build.

#### Scope ON for M21

| Area | Included |
|---|---|
| Shell completions | `insular completions <shell>` prints a completion script for bash, zsh, fish, PowerShell, and elvish |
| LSP diagnostics | Publish analyzer diagnostics for open `.html` files |
| LSP go-to-definition | Jump from a component tag to its `.html` file |
| LSP prop autocomplete | Suggest prop names inside a component tag |
| LSP hover | Show prop and directive documentation |

#### Scope OFF for M21

| Area | Excluded |
|---|---|
| LSP rename | Rename component tags across the project; deferred to a later milestone |
| LSP formatting | Rely on editor HTML formatters for now |
| LSP code actions | No quick fixes or refactorings in v1 |
| Global bridge-links intercept | Already deferred from M20 |

#### API / authoring additions

```sh
# Generate and install shell completions
insular completions bash > /usr/local/etc/bash_completion.d/insular
insular completions zsh > /usr/share/zsh/site-functions/_insular
insular completions fish > ~/.config/fish/completions/insular.fish
```

```sh
# Start the language server (stdio is the default transport)
insular-lsp
# or
insular lsp
```

#### Tickets

| Ticket | Work | Acceptance | Status |
|---|---|---|---|
| T21.1 | Shell completions command | `insular completions <shell>` prints a working completion script | Done |
| T21.2 | LSP crate scaffold | `insular-lsp` starts and responds to `initialize` over stdio | Done |
| T21.3 | LSP diagnostics | Open a page with an error; editor shows it within 1 s | Done |
| T21.4 | Component go-to-definition | Ctrl+click a component tag jumps to its `.html` file | Done |
| T21.5 | Prop autocomplete | Inside `<my-comp \|`, get prop names from component analysis | Done |
| T21.6 | Hover for props/directives | Hover over `:bridge` or a prop shows docs | Done |

---

### M22 — v0.3 compile-time codegen with `mrk-*`

Status: **done**.

v0.2 ships typed builders that still parse `.html` at runtime. v0.3 rewrites `insular-macros` to generate static `mrk_components::Component` trees at compile time, backed by extensions to `mrk-components` and `mrk-ir` that we own and co-design. `mrk-css` is integrated optionally for design-token/CSS processing.

#### Scope ON for v0.3

| Area | Included |
|---|---|
| `mrk-components` extensions | `PropType::Nodes`/`Null`, `Expr::Slot`, `Expr::If`, `Expr::Each`, `Expr::Eval` |
| `mrk-ir` extensions | Wire-format support for the new `PropType`/`Expr` variants |
| `insular-macros` rewrite | Static codegen from analyzed HTML to `mrk_components::Component`; keep v0.2 public API |
| Parity | Interpreter and generated `Component::render` produce byte-identical output for every fixture |
| `mrk-css` integration | Opt-in build-time CSS validation and design-token generation |

#### Scope OFF for v0.3

| Area | Excluded |
|---|---|
| New component syntax | v0.1/v0.2 `.html` syntax is frozen; v0.3 only changes how it compiles |
| Breaking builder API | `Card::new().title(...).render()` stays source-compatible |
| Mandatory CSS processing | `mrk-css` is opt-in via `insular.json` |

#### Tickets

| Ticket | Work | Acceptance | Status |
|---|---|---|---|
| T22.1 | Wire `mrk-components`/`mrk-ir` into insular workspace | `cargo check -p insular-macros` resolves local `mrk-*` crates; commits land in both repos | Done |
| T22.2 | Extend `mrk-components` for insular features | New `PropType`/`Expr` variants render correctly with standalone tests in `mrk-components` | Done |
| T22.3 | Update `mrk-ir` codec | Round-trip encode/decode of extended components passes; `mrk-components` tests still pass | Done |
| T22.4 | Rewrite `insular-macros` codegen | `components!("..." as ui)` emits static builders; `examples/app` builds and renders | Done |
| T22.5 | Parity harness | Every fixture and gallery component matches interpreter output; test fails on divergence | Done |
| T22.6 | `mrk-css` opt-in integration | `insular check` reports CSS syntax errors when enabled; design-token pass generates expected variables | Done |
| T22.7 | v0.3 release prep | `cargo test --workspace`, `cargo machete`, gallery e2e pass; version bumped to `0.3.0` | Done |

---

### M23 — Email composition with `insular-email`

Status: **done**.

Add a dedicated email surface to insular: a separate `insular-email` crate that renders insular components to email-client-safe HTML, plus an `insular email` CLI subcommand. The design mirrors react.email's component model but keeps insular's HTML-first, React-free authoring model.

#### Scope ON for M23

| Area | Included |
|---|---|
| `insular-email` crate | `EmailTemplate::load(path)` and `render(&props) -> String`; strips islands, salt, and JavaScript; wraps output in email boilerplate |
| Built-in email components | `Container`, `Section`, `Row`, `Column`, `Text`, `Button`, `Image`, `Link`, `Divider` with inline-only styles |
| CLI subcommand | `insular email render <file> [--props <json>] [--out <file>]`; gated behind the `email` feature in `insular-cli` |
| Rust backend API | Render email HTML from a Rust server or job by passing a props bag |

#### Scope OFF for M23

| Area | Excluded |
|---|---|
| CSS inlining from stylesheets | Components own inline styles; no build-time CSS inlining step |
| Preview UI | v0.1 only emits HTML; no Litmus-like client previews |
| Plain-text fallback | Deferred to a follow-up ticket |
| MJML-style XML syntax | Components are authored as normal `.html` files |

#### API / authoring additions

```rust
use insular_email::{EmailTemplate, EmailProps};

let template = EmailTemplate::load("components/welcome-email.html")?;
let props = EmailProps::from_json(r#"{"name":"Ada"}"#)?;
let html: String = template.render(&props)?;
```

```sh
insular email render components/welcome-email.html --props '{"name":"Ada"}' --out dist/welcome-email.html
```

```html
<!-- components/email/button.html -->
<table role="presentation" border="0" cellpadding="0" cellspacing="0" style="border-collapse: separate; width: auto;">
  <tr>
    <td align="center" bgcolor="{{ bg | default('#000000') }}" style="border-radius: {{ radius | default('4px') }};">
      <a href="{{ href }}" style="display: inline-block; padding: 12px 24px; color: {{ color | default('#ffffff') }}; text-decoration: none;">
        {{ text }}
      </a>
    </td>
  </tr>
</table>
```

#### Tickets

| Ticket | Work | Acceptance | Status |
|---|---|---|---|
| T23.1 | Create `crates/insular-email`; `EmailTemplate::load` and `render` with boilerplate wrapper | A minimal template renders to a valid email `<html>` document; tests pass | Done |
| T23.2 | Strip JS, islands, salt, and bridge attributes from rendered output | Rendered email contains no `<script>`, no `data-insular-*`, and no island/salt directives | Done |
| T23.3 | Built-in email components: `Container`, `Section`, `Row`, `Column`, `Text` | A layout-only email renders with table-based markup and inline styles | Done |
| T23.4 | Built-in email components: `Button`, `Image`, `Link`, `Divider` | A welcome-email fixture renders correctly across sample props | Done |
| T23.5 | `insular email render` CLI subcommand gated behind the `email` feature | CLI produces identical HTML to the Rust API; supports `--props` and `--out`; command only appears when `insular-cli` is built with `--features email` | Done |

---


### M24 — Modularize large source files

Status: **done**.

Break down Rust source files that exceed 200 lines into smaller modules so the
codebase is easier for humans and agents to read, navigate, and maintain. The
refactoring must be purely structural: no behavior changes, all existing tests
must keep passing, and public APIs should stay stable.

#### Scope ON for M24

| Area | Included |
|---|---|
| Target files | `crates/insular/src/site/build.rs`, `crates/insular-core/src/template/analyze.rs`, `crates/insular/src/view_engine.rs`, `crates/insular-cli/src/gallery.rs`, `crates/insular-core/src/template/render.rs`, `crates/insular-cli/src/add.rs`, and other files over 200 lines |
| Split strategy | Group related functions/impl blocks into submodules by responsibility (e.g. `view_engine/page.rs`, `view_engine/content.rs`, `render/element.rs`, `render/component.rs`) |
| Safety | Preserve exact public APIs and byte-identical behavior; keep tests in module-local `#[cfg(test)]` blocks or move to `tests/` |
| Order | Start with the cleanest splits (`view_engine.rs`, `render.rs`) before the largest (`build.rs`, `analyze.rs`) |

#### Scope OFF for M24

| Area | Excluded |
|---|---|
| Behavior changes | No feature changes, no bug fixes, no new capabilities |
| Test rewrites | Existing tests move with their code; no deletion of coverage |
| Macro-generated code | `insular-macros` internals only refactored if the split is trivial |

#### Target splits

| File | Proposed modules |
|---|---|
| `crates/insular/src/view_engine.rs` | `view_engine/mod.rs`, `view_engine/page.rs`, `view_engine/content.rs`, `view_engine/assets.rs` |
| `crates/insular-core/src/template/render.rs` | `render/mod.rs`, `render/element.rs`, `render/component.rs`, `render/salt.rs`, `render/slot.rs` |
| `crates/insular-cli/src/gallery.rs` | `gallery/mod.rs`, `gallery/handlers.rs`, `gallery/preview.rs`, `gallery/assets.rs` |
| `crates/insular-cli/src/add.rs` | `add/mod.rs`, `add/source.rs`, `add/fetch.rs`, `add/install.rs`, `add/lock.rs` |
| `crates/insular-core/src/template/analyze.rs` | `analyze/mod.rs`, `analyze/import.rs`, `analyze/salt.rs`, `analyze/bridge.rs`, `analyze/element.rs`, `analyze/component.rs` |
| `crates/insular/src/site/build.rs` | `build/mod.rs`, `build/options.rs`, `build/dynamic.rs`, `build/sitemap.rs`, `build/output.rs`, `build/page.rs` |

#### Tickets

| Ticket | Work | Acceptance | Status |
|---|---|---|---|
| T24.1 | Split `crates/insular/src/view_engine.rs` into modules | File size under 200 lines per module; all tests pass | Done |
| T24.2 | Split `crates/insular-core/src/template/render.rs` into modules | File size under 200 lines per module; parity tests pass | Done |
| T24.3 | Split `crates/insular-cli/src/gallery.rs` into modules | Gallery builds and tests pass | Done |
| T24.4 | Split `crates/insular-cli/src/add.rs` into modules | Add command tests pass | Done |
| T24.5 | Split `crates/insular-core/src/template/analyze.rs` into modules | Analyzer tests pass | Done |
| T24.6 | Split `crates/insular/src/site/build.rs` into modules | Site build tests pass; byte-reproducible output | Done |

---
