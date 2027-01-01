## 9. Contract and acceptance criteria


Per the styleguide, every behavior below is written as executable acceptance criteria. Implementation order: write the failing test first, then the code.

**Reading the tables:** "compile error" means the analyzer rejects the input: `insular check`/`build` fails with a `file:line:col` diagnostic and no output is written. In 0.2 the same diagnostic is also surfaced by the macro. "Compiled" in the When column means the template was parsed and analyzed by either path.

### 9.1 Composition

| Given | When | Then |
|---|---|---|
| `card.html` imported as `<card>` | the file renders | the card's content appears in place of the tag |
| `card.html` not imported | `<card>` appears in the file | it renders literally as `<card></card>` |
| two imports with the same stem | the file is analyzed | a compile error names both import lines |
| `card.html` imports `avatar.html` | a third file imports only `card.html` | `<avatar>` is not available in the third file |
| `<link rel="stylesheet" href="x.css">` | the file renders | it renders literally as `<link rel="stylesheet" href="x.css">` |
| `<link rel="insular-import preload" href="./card.html">` | the file is analyzed | a compile error points at `rel` |
| `<link rel="insular-import" href="./card.html">…</link>` | the file is analyzed | a compile error: imports are void |
| an import sharing a line with content | the file is analyzed | a compile error points at that line |
| an import inside `<head>` of a full document | the file renders | `<card>` resolves and the import leaves no output |
| `<link rel="INSULAR-IMPORT" href="./card.html">` | the file is analyzed | it is treated as an import |

### 9.2 Slots

| Given | When | Then |
|---|---|---|
| a component with `<slot>` | the caller passes children | children render where the slot is |
| a component with `<slot name="footer">` | the caller passes `<template slot="footer">` | template children render at the named slot |
| a slot with fallback content | the caller passes nothing | fallback renders |
| a slot with fallback content | the caller passes content | fallback does not render |
| slot content references `{{ user.name }}` | the caller's `user` is set | the caller's value is used |
| a component with no `<slot>` | the caller passes children | compile error |

### 9.3 Directives

| Given | When | Then |
|---|---|---|
| `:each="item in items"` over 3 items | rendered | the element repeats 3 times |
| `:each="(item, i) in items"` | rendered | `i` is 0, 1, 2 |
| `:each` over a non-list | rendered | zero iterations |
| `:if="false"` | rendered | the element is absent |
| `:if` / `:else-if` / `:else` chain | the first condition is false and the second true | only the `:else-if` branch renders |
| `:else` without a preceding `:if` | analyzed | compile error |
| `{{ user.name }}` in text | `user.name` is `<b>` | output is `&lt;b&gt;` |
| `:html="fragment"` | `fragment` is `<b>x</b>` | output is `<b>x</b>` |
| `:html` with child nodes | analyzed | compile error |
| unknown `:nope` attribute | analyzed | compile error |

### 9.4 Props and forwarding

| Given | When | Then |
|---|---|---|
| `<card title="Hi">` | rendered | `title` is the string `"Hi"` |
| `<card disabled>` | rendered | `disabled` is `true` |
| `<card user="{{ user }}">` | `user` is a map | the map is passed, not a string |
| `<card id="caller" class="extra">` | the component root has `id="card" class="base"` | output is `id="caller"` and `class="base extra"` |
| `<card data-x="1">` | the component root has `data-x="0"` | output is `data-x="1"` |
| a prop set twice under kebab and snake names | analyzed | compile error |
| a missing prop | rendered | `Null`; no panic |

### 9.5 Escaping

| Given | When | Then |
|---|---|---|
| text interpolation of `a < b & c` | rendered | `a &lt; b &amp; c` |
| attribute interpolation of `"quoted"` | rendered | `&quot;quoted&quot;` |
| `:html` of `<b>x</b>` | rendered | raw `<b>x</b>` |
| a `Null` attribute value | rendered | the attribute is omitted |
| a `false` boolean attribute | rendered | the attribute is omitted |
| a `true` boolean attribute | rendered | the attribute is bare |

### 9.6 Islands

| Given | When | Then |
|---|---|---|
| `<card :island="user-card" user="{{ user }}">` | rendered | each root has `data-insular-island="user-card"` |
| the same | rendered | `data-insular-props` decodes to `{"user":{…}}` |
| `:island` on a literal `<div>` | analyzed | compile error |
| a component with two roots and `:island` | rendered | both roots carry the attributes |
| an island component whose template has no element root | analyzed | located diagnostic at the `:island` invocation naming the component |
| an island range containing an unstamped sibling element | mounted | only elements stamped with a non-empty `data-insular-island` mount |
| a stray or unbalanced range end marker | scanned | ignored without discarding a pending start in another parent |

### 9.7 Diagnostics

| Given | When | Then |
|---|---|---|
| an unclosed `<div>` | compiled | one diagnostic with `file:line:col` |
| a missing import target | compiled | one diagnostic at the import line |
| a malformed directive expression | compiled | one diagnostic pointing at the attribute |
| any malformed fixture | compiled | no panic (in 0.2, no proc-macro panic) |

### 9.8 Site behavior

| Given | When | Then |
|---|---|---|
| `pages/about.html`, sidecar `{"title": "About"}` | built | `title` is `"About"` |
| `data/nav.json`, sidecar with key `nav` | built | the sidecar value wins |
| `site` in `insular.json`, a sidecar with key `site` | loaded | an error: reserved prop name |
| a data file whose stem is not an identifier (`my-posts.json`) | loaded | an error naming the file |
| a sidecar for a nonexistent page | loaded | an error naming the orphan |
| a sidecar whose JSON is not an object | loaded | an error |
| `prop_check: "strict"`, page uses `{{ missing }}` | checked | one diagnostic naming the page and location |
| same, sidecar has `"missing": null` | checked | no diagnostic; renders empty |
| `prop_check: "lenient"`, page uses `{{ missing }}` | checked | no diagnostic; renders empty |
| `:each` binding used in a page expression | checked | never reported as a missing page prop |
| component invoked in a page with an unknown prop | checked | no diagnostic (components are lenient) |
| `insular.json` with an unknown key | loaded | an error naming the key |
| `insular.json` with several unknown keys, invalid aliases, theme entries, or fields | loaded | one error reporting every finding in deterministic key order, naming each key |
| `insular.json` with `motion: {"styles": "external"}` | loaded | an error naming `motion.styles` |
| `motion: {"styles": "stylesheet"}` (default), page with motion initial declarations | built | motion element has a stable `data-insular-motion-style` id and no motion `style=`; a sorted, deduped `motion-<hash>.css` asset is linked before author stylesheets |
| `motion: {"styles": "inline"}`, page with motion initial declarations | built | motion element keeps merged inline `style=` and no `data-insular-motion-style` or motion CSS asset |
| stylesheet mode page rendered per-request through `ViewEngine` | rendered | response includes a `<style data-insular-motion-rules>` block with the rendered motion declarations |
| `out` set to `.` or `..` or an absolute path outside the root | built | refuses before deleting anything |
| `out` containing `.git` | built | refuses before deleting anything |
| `layout: "base"` in config, page sidecar without `layout` | built | page renders through `base` |
| page sidecar `"layout": null`, config has `layout: "base"` | built | page renders with no layout |
| page sidecar `"layout": "wide"` | built | `layouts/wide.html` is used |
| config names a missing layout | built | an error naming the page and the expected path |
| page is a full document and config sets a layout | built | an error: full documents cannot use a layout |
| page contains `<slot>` | checked | an error: pages have no caller |
| page has a top-level `<template slot="aside">` | built | it fills the layout's `aside` slot; the rest fills the default slot |
| layout with a slot fallback, page passes nothing | built | fallback renders |
| `url_style: "pretty"`, `pages/about.html` | built | `dist/about/index.html` |
| `url_style: "file"`, `pages/about.html` | built | `dist/about.html` |
| `pages/404.html` in either style | built | `dist/404.html`, URL `/404.html` |
| `pages/about.html` and `pages/about/index.html`, pretty | built | an error naming both sources |
| `static/style.css` | built | `dist/style.css` is byte-identical |
| a static file and a page map to the same output | built | an error naming both |
| `site.base_url = "https://example.com/blog"` | built | `page.url` is `https://example.com/blog/about/` for `pages/about.html` |
| no `site.base_url`, `pages/about.html` | built | `page.url` is `/about/` |
| any site | built twice | the two output trees are byte-identical |
| a page with a template error | built | the build fails; nothing is written; previous `out` intact |
| `insular build --no-clean` on a dirty `out` | built | writes over files, deletes nothing |
| `insular new demo` | the scaffold is built | `dist/index.html` exists; no Rust involved |
| `insular check` on a clean site | run | exit 0 |
| `insular check` on a site with one bad page | run | exit 1, one diagnostic |
| a watched source path cannot be registered by the filesystem watcher | `insular dev` runs | exits non-zero with an error naming the path |
| the components directory cannot be registered by the filesystem watcher | `insular gallery` runs | exits non-zero with an error naming the path |

### 9.9 JS companion runtime (M8.1)

| Given | When | Then |
|---|---|---|
| an island module with `init`/`update`/`view` | mounted on a `[data-insular-island]` root | the initial view is rendered inside the root |
| the island's view has a button with `onclick: () => send(msg)` | the button is clicked | `update` receives the message and the view re-renders |
| `update` returns an `IslandEvent.task` | the task resolves | the task can call `send` with a follow-up message |
| `update` returns an `IslandEvent.emit(name, detail)` | the event runs | a `CustomEvent` with `name` and `detail` is dispatched from the island root |
| the island exports `listen` with `Listen.on('click', ...)` | the island mounts | the listener is attached and sends messages on matching events |
| two island roots exist on the same page | the runtime mounts all | each island has its own model and update loop |

### 9.12 Directory components (T3.8)

| Given | When | Then |
|---|---|---|
| `components/button/button.html` exists | `insular gallery` indexes components | `button` appears and renders using `button/button.preview.json` |
| `components/button/button.html` and `components/button/button.css` exist | the gallery previews `button` | the preview page loads `button.css` |
| `components/button.html` and `components/button/button.html` both exist | `insular check` runs | only the flat `button.html` is checked (flat wins) |
| `components/card/card.html` has a parse error | `insular check` runs | the diagnostic points to `card/card.html` |

### 9.13 Island asset pipeline (M8.4)

| Given | When | Then |
|---|---|---|
| a page uses `<cart :island="cart">` and `components/cart/cart.{html,js,css}` exist | `insular build` runs | `out/islands/cart.{view.js,js,css}` exist and the page links to the CSS and JS |
| a page uses `<card :island="user-card">` and `components/card.{html,js,css}` exist | `insular build` runs | `out/islands/user-card.{view.js,js,css}` are emitted from the `card` component |
| a page uses a non-island component | `insular build` runs | no `out/islands/` files are created for that component |
| a page uses any island | `insular build` runs | `out/islands/` contains the embedded runtime modules (`runtime.js`, `vdom.js`, `expr.js`, `diffpatch.js`, `island.js`) |
| an island template contains unsupported JS codegen features | `insular build` runs | the build reports a diagnostic and writes nothing |

### 9.14 Component snapshot testing (T3.9)

| Given | When | Then |
|---|---|---|
| `components/button/tests/default.test.json` exists with `props` | `insular test` runs | the component renders and compares to `default.snapshot.html` |
| `components/button/tests/primary.test.json` exists with `props` and `"js": true` | `insular test` runs | both `primary.snapshot.html` and `primary.snapshot.js` are checked |
| `components/dropdown/tests/default.test.json` exists and the template uses `@click` | `insular test` runs | `default.snapshot.html` is checked and `default.snapshot.salt.js` is generated and compared |
| `components/card.tests/default.test.json` sets `"js": false` | `insular test --update` runs | only the HTML snapshot is generated; JS codegen errors are ignored |
| a snapshot exists but the rendered output differs | `insular test` runs | a diagnostic shows the file path and a line-by-line diff |
| a snapshot is missing | `insular test` runs | the snapshot is created from current output and reported as created; the run succeeds |
| snapshots are missing or stale | `insular test --update` runs | the snapshots are regenerated from current output |
| a snapshot destination cannot be written (read-only directory, blocked path, disk full) | `insular test` or `insular test --update` runs | the failure names the snapshot path and the run exits non-zero; no snapshot is reported as created |

### 9.10 JS view codegen (M8.2)

| Given | When | Then |
|---|---|---|
| a component HTML file with a single root element, no directives, no interpolation, no child components, and no slots | the static-shell generator runs | it emits a `view(model, send)` module importing `@insular/runtime` |
| the generated view is mounted on a server-rendered `[data-insular-island]` root | the initial model matches the server props | the hydrated DOM is byte-identical to the server render (no patches applied) |
| a component contains directives, interpolation, child components, slots, fragments, or multiple roots | the static-shell generator sees it | it reports an unsupported-feature error instead of emitting incorrect JS |

### 9.11 JS directive-aware codegen (M8.3)

| Given | When | Then |
|---|---|---|
| a component uses `{{ expr }}` in text or attributes | the generator runs | the emitted JS evaluates the expression with `get(model, ...)` and escapes the result |
| a component uses `:html="expr"` | the generator runs | the emitted JS emits `raw(get(model, ...))` |
| a component uses `:if="expr"`, `:else-if="expr"`, `:else` chains | the generator runs | the emitted JS uses `truthy(get(model, ...))` ternary chains |
| a component uses `:each="item in expr"` | the generator runs | the emitted JS maps over the list and scopes the binding |
| the generated view is mounted on a server-rendered `[data-insular-island]` root | the model matches the server props | the hydrated DOM matches the server-rendered bytes for every directive fixture |

### 9.15 Versioned components and `insular component add` / `insular component package`

| Given | When | Then |
|---|---|---|
| `components/button/manifest.json` exists with `version: "1.0.0"` and `components/button/button.html` exists | `<link rel="insular-import" href="./button">` is analyzed | tag `<button>` resolves to the root `button.html` |
| `components/button/manifest.json` exists with `version: "1.0.0"` and no root `button.html`, but `dist/v1.0.0/button.html` exists | `<link rel="insular-import" href="./button">` is analyzed | tag `<button>` resolves to `dist/v1.0.0/button.html` |
| `components/button/manifest.json` exists with `version: "1.0.0"` and `dist/v1.0.0/` and `dist/v2.0.0/` exist | `<button :version="2.0.0">` is rendered | resolves to `dist/v2.0.0/button.html` |
| `<button :version="2.0.0">` but `dist/v2.0.0/button.html` is missing | analyzed | compile error naming the missing version |
| `<div :version="1.0.0">` | analyzed | compile error: `:version` only applies to versioned components |
| `<button :version="2.0.0">` but `components/button` is not versioned (no manifest) | analyzed | compile error |
| `insular component package` runs inside `components/button/` with root `button.html` and `manifest.json` `version: "1.0.0"` | command completes | `dist/v1.0.0/button.html` exists and `dist/v1.0.0/manifest.json` contains SHA-256 hashes matching the files |
| `insular component add https://example.com/components/button` runs | command completes | local `components/button/manifest.json` and `components/button/dist/v<default>/*` are created, hashes verified |
| `insular component add https://example.com/components/button/v2.0.0` runs | command completes | `components/button/dist/v2.0.0/*` are created and root manifest version is updated to `2.0.0` |
| `insular component add` downloads a version whose local hash already matches | command completes | files are not overwritten; reported as already present |
| `insular component add` downloads a version whose local hash differs for the same version | command runs | error: version collision / hash mismatch |
| a root or version `manifest.json` is missing or wrong-types several fields or entries | parsed by the analyzer or a component command | one error naming every missing/wrong-typed field and entry in stable field order |

### 9.16 Component scaffolding (`insular component generate`)

| Given | When | Then |
|---|---|---|
| `insular component generate my-card` runs in a project with `components/` | command completes | `components/my-card/my-card.html`, `.css`, `.js`, `.preview.json`, and `tests/default.test.json` exist |
| `insular component generate my-card --flat` runs | command completes | `components/my-card.html`, `.css`, `.js`, `.preview.json`, and `components/tests/my-card/default.test.json` exist |
| `insular component generate my-card --no-css --no-js` runs | command completes | only `my-card.html`, `.preview.json`, and the test fixture are created |
| `insular component generate my-card --island` runs | command completes | `my-card.js` contains a minimal island `init` export |
| `insular component generate button` runs | command runs | error: `button` collides with a standard HTML element |
| any generated file already exists | command runs | error naming the existing file; nothing is overwritten |
| a generated directory component is built or previewed | `insular test --update` then `insular test` runs | the default fixture snapshot passes |

### 9.17 Design-system theming (M10)

| Given | When | Then |
|---|---|---|
| `insular.json` contains `theme: ["themes/acme.css"]` | `insular build` runs | every rendered page links `/themes/acme.css` in `<head>` before `</head>` |
| `insular.json` contains `theme: ["themes/primitives.css", "themes/acme.css"]` | `insular build` runs | both files are linked in the order declared |
| a component CSS rule uses `var(--button-bg, var(--color-action-primary))` | the site theme defines `--color-action-primary` but not `--button-bg` | the rendered component uses the `--color-action-primary` fallback value |
| a component CSS rule uses `var(--button-bg)` | the site theme defines `--button-bg: #f90` | the rendered component uses `#f90` |
| the gallery serves components and `themes/` contains two or more CSS files | the user selects a theme from the gallery toolbar | the preview reloads with `data-theme` set to the selected file stem |
| a theme file is edited while `insular dev` is running | the watcher detects the change | the browser reloads |

### 9.18 Nested component directories and aliasing (M11)

| Given | When | Then |
|---|---|---|
| `components/about/team.html` exists | a page imports it with `<link rel="insular-import" href="../components/about/team.html" as="about-team">` | tag `<about-team>` renders the component |
| `insular.json` contains `aliases: {"shadcn-button": "components/shadcn/button"}` | a page imports `<link rel="insular-import" href="shadcn-button">` | tag `<shadcn-button>` resolves to `components/shadcn/button` and renders |
| `insular.json` contains `aliases: {"button": "components/shadcn/button"}` | `insular check` runs | error: alias key `button` collides with a standard HTML element |
| two imports resolve to the same tag without `as` | `insular check` or `insular build` runs | error naming the duplicate tag and the conflicting imports |
| `components/about/team.css` exists and the component is used on a page | `insular build` runs | CSS is emitted to `out/components/about/team.css` and linked as `/components/about/team.css` |
| `components/about/team.html` and `components/home/team.html` both exist, imported as `as="about-team"` and `as="home-team"` | `insular build` runs | both render and their CSS files do not collide |
| an alias key shadows an existing file path | `insular build` runs | alias wins; a warning is emitted |

### 9.19 Component lifecycle `--as` flags

| Given | When | Then |
|---|---|---|
| `insular component add <url> --as shadcn-button` | the component manifest name is `button` | installed into `components/shadcn-button/`; lock entry is `shadcn-button@<version>`; manifest still names `button` |
| `insular component add <url> --as shadcn-button` and `components/shadcn-button/manifest.json` already exists as a local component | `insular component add` runs | error: local name collision |
| `insular component clone <url> --as shadcn-button` | the component source name is `button` | cloned into `components/shadcn-button/` with files renamed to `shadcn-button.{html,css,js/ts}` |
| `insular component add <url> --as button` | `button` is a standard HTML element | error: invalid `--as` name |

### 9.20 Component update and downgrade

| Given | When | Then |
|---|---|---|
| `insular component add https://example.com/components/button` installed `button@1.0.0` and the remote default version is now `2.0.0` | `insular component update button` runs | `button` is updated to `2.0.0`; lock and root manifest are updated; dependents' graph edges point to `button@2.0.0` |
| `button@1.0.0` is installed and `https://example.com/components/button/v2.0.0` exists | `insular component update button --version 2.0.0` runs | `button` is updated to `2.0.0` |
| `button@1.0.0` is installed and the remote default version is still `1.0.0` | `insular component update button` runs | reported as already up to date; nothing is written |
| `button@2.0.0` is installed | `insular component downgrade button --version 1.0.0` runs | `button` is downgraded to `1.0.0` |
| `button@1.0.0` is installed | `insular component downgrade button --version 1.0.0` runs | error: target is not lower than current |
| `button@1.0.0` is installed | `insular component downgrade button --version 2.0.0` runs | error: target is not lower than current |
| `button@1.0.0` is installed and local files in `dist/v1.0.0/` differ from the lock hash | `insular component update button --version 2.0.0` runs | error: local modifications detected |
| `button@1.0.0` is installed, `dist/v2.0.0/` already exists with a different hash than the remote | `insular component update button --version 2.0.0` runs | error: version collision / hash mismatch |
| the scenario above | `insular component update button --version 2.0.0 --force` runs | the local `dist/v2.0.0/` is overwritten |
| `button@1.0.0` and `card@1.0.0` (which depends on button) are installed, both have newer default versions | `insular component update --all` runs | both are updated; the plan is displayed and confirmed before any write |
| `insular component update button` runs in interactive text mode | the plan is shown | a `[y/N]` prompt is presented; answering `n` aborts with no changes |
| `insular component update button --dry-run` runs | the plan would update | no files are written and the intended change is printed |
| `insular component update button` runs in JSON mode without `--yes` | — | error: JSON mode requires `--yes` or `--dry-run` |

### 9.21 Dynamic routes (T15.1)

| Given | When | Then |
|---|---|---|
| `pages/blog/[slug].html` and `pages/blog/[slug].json` with `[{ "params": { "slug": "hello" }, "props": { "title": "Hello" } }]` | `insular build` runs | `dist/blog/hello/index.html` exists and receives `slug` and `title` as props |
| `pages/blog/[slug].html` exists without `pages/blog/[slug].json` | `insular check` runs | error: missing sidecar for dynamic route |
| `pages/blog/[slug].json` contains an entry missing `params.slug` | `insular check` runs | error naming the missing parameter |
| `pages/blog/[slug].json` contains duplicate `params.slug` values | `insular check` runs | error naming the duplicate value |
| `pages/blog/[slug].html` and `pages/blog/about.html` both exist | `insular build` runs | error: dynamic route collides with static page |
| `params.slug` contains `/` or `..` | `insular check` runs | error: invalid slug value |
| `pages/blog/[slug].json` has `props.cover = "/img/cover.png"` and the template uses `<img src="{{ static(cover) }}">` | `insular build` runs | the rendered `src` points to the hashed static URL |

### 9.22 Sitemap and robots (T15.3)

| Given | When | Then |
|---|---|---|
| `site.url` is `"https://example.com"` and the site has `pages/about.html` | `insular build` runs | `dist/sitemap.xml` contains `https://example.com/about/` |
| `site.sitemap.exclude` is `["/drafts/*"]` and `pages/drafts/secret.html` exists | `insular build` runs | `/drafts/secret/` is absent from `sitemap.xml` and `Disallow: /drafts/` is in `dist/robots.txt` |
| `site.url` is missing | `insular build` runs | sitemap and robots are skipped; a warning is reported |
| the site is built twice | `insular build` runs twice | both `sitemap.xml` files are byte-identical |

### 9.23 Content-hashed static assets (T15.4)

| Given | When | Then |
|---|---|---|
| `static/img/logo.png` exists and a page has `<img src="/static/img/logo.png">` | `insular build` runs | `dist/static/img/logo.<hash>.png` exists and the rendered `<img>` points to it |
| `components/card/card.css` contains `url(/static/img/logo.png)` | `insular build` runs | the emitted CSS points to `logo.<hash>.png` |
| `components/card/card.js` contains a string literal `"/static/img/logo.png"` | `insular build` runs | the emitted JS points to `logo.<hash>.png` |
| the same `static/` tree is built twice | `insular build` runs twice | hashes and `dist/assets.json` are byte-identical |
| a page has `<img src="{{ static('img/logo.png') }}">` | `insular build` runs | the rendered `src` points to the hashed static URL |
| `static/projects/2026/cover/hero.jpg` exists | `insular build` runs | `dist/static/projects/2026/cover/hero.<hash>.jpg` exists |
| `components/button.css` exists and a page has `<link href="{{ components('button.css') }}">` | `insular build` runs | the rendered `href` points to `/components/button.<hash>.css` |
| `components/shadcn/button/button.css` exists and a page has `<link href="{{ components('shadcn/button/button.css') }}">` | `insular build` runs | the rendered `href` points to `/components/shadcn/button/button.<hash>.css` |
| a page has `<a href="{{ root('/about') }}">` | `insular build` runs | the rendered `href` is `/about/` (pretty URL) or `/about.html` (file URL) |
| a page uses `{{ static('img/missing.png') }}` | `insular check` runs | error naming the missing file and the referencing page |
| a page uses `{{ components('missing.css') }}` | `insular check` runs | error naming the missing component asset and the referencing page |

### 9.24 Data collections (T15.2)

| Given | When | Then |
|---|---|---|
| `collections/blog/hello-world.json` exists with `{ "title": "Hello" }` | a template uses `{{ collections.blog[0].title }}` | it renders `Hello` |
| `collections/blog/a.json` and `collections/blog/b.json` exist | a template iterates `collections.blog` | records appear sorted by filename: `a`, then `b` |
| `collections/blog/post.json` is a top-level array | `insular check` runs | error: collection record must be an object |
| `data/nav.json` and `collections/nav/` both exist | `insular build` runs | both `data.nav` and `collections.nav` are available independently |

### 9.25 Markdown content pages (M16)

| Given | When | Then |
|---|---|---|
| `content/blog/hello.md` exists with frontmatter `title: Hello` and markdown body | `insular build` runs | `dist/blog/hello/index.html` exists; `page.title` is `"Hello"`; `page.content` is the rendered HTML body |
| `content/blog/hello.md` exists without frontmatter | `insular build` runs | `page.content` is the rendered HTML; all other props are `Null` |
| `content/blog/hello.md` has frontmatter `layout: post` | `insular build` runs | `layouts/post.html` wraps the page; `page.content` fills a slot or `:html` binding |
| `content/blog/hello.md` has no `layout` and `insular.json` sets `layout: base` | `insular build` runs | `layouts/base.html` wraps the page |
| `content/blog/hello.md` has frontmatter `layout: null` and config sets `layout: base` | `insular build` runs | page renders with no layout |
| `content/blog/hello.md` has a sidecar `content/blog/hello.json` with `author: Ada` | `insular build` runs | `page.author` is `"Ada"`; sidecar values override frontmatter values with the same key |
| `content/blog/hello.md` references `![Alt](static('img/hero.jpg'))` | `insular build` runs | the image `src` is rewritten to the hashed static URL |
| `content/blog/hello.md` references `![Alt](img/hero.jpg)` and `static/img/hero.jpg` exists | `insular build` runs | the image `src` is rewritten to the hashed static URL |
| `content/blog/hello.md` references `![Alt](img/missing.jpg)` | `insular check` runs | error naming the missing file and the markdown source |
| `insular.json` sets `markdown_output: true` and `content/blog/hello.md` exists | `insular build` runs | `dist/blog/hello/index.html` exists and `dist/blog/hello/index.md` exists with the original markdown body |
| `insular.json` sets `markdown_output: true` and `pages/about.html` exists | `insular build` runs | `dist/about/index.html` exists and `dist/about/index.md` exists with a best-effort markdown rendering of the page body |
| `content/blog/` contains two or more `.md` files | a template iterates `collections.blog` | records appear sorted by filename, each record contains frontmatter fields plus `url`, `path`, and `content` |
| `content/blog/hello.md` has malformed YAML frontmatter | `insular check` runs | error with `file:line:col` pointing at the frontmatter |
| `content/blog/hello.md` has a top-level HTML block | `insular build` runs | the HTML is preserved in `page.content`; it is not escaped |

### 9.26 MDX content imports and `{{ content() }}` helper

| Given | When | Then |
|---|---|---|
| `content/guide.md` and `content/blog/post.mdx` exist and an MDX file imports them with `@insular/content/guide.md` and `@insular/content/blog/post.mdx` | `insular check` and `insular build` run | the content documents resolve against the site's `content/` root independent of the MDX file's depth and render with props |
| `pages/index.html`, a layout, or a component imports `<link rel="insular-import" href="{{ content('shared/snippet.md') }}" as="snippet">` | `insular build` runs | the markdown document resolves against the site's `content/` root and renders as tag `snippet` |
| a markdown content page uses `<link rel="insular-import" href="{{ content('shared/snippet.md') }}">` in raw HTML | `insular build` runs | the markdown document resolves and renders as a component |
| a content import is missing, has a non-markdown extension, escapes the content root, or no content root is configured | analysis runs | a located `file:line:col` diagnostic names the problem |
| relative imports, `@insular/components/...` MDX imports, and bare-package rejection are used alongside `@insular/content/...` | `insular check` runs | existing resolution and rejection rules are unchanged |

---

