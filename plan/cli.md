## 7. Static sites and CLI


Binary: `insular`. The site model is the v0.1 product; the CLI is its user interface. The work lives in `insular::Site` (§5.6) so it can be tested without spawning a process.

### 7.1 Directory layout

```
site/
├── insular.json          # config, optional (defaults apply)
├── pages/                # pages: .html or .tsx, optional <stem>.json sidecar
│   ├── index.html
│   └── about.html
├── layouts/              # layouts/<name>.html or layouts/<name>.tsx
│   └── base.html
├── components/           # imported with relative paths
│   └── card.html
├── data/                 # data/<stem>.json is exposed as prop <stem>
│   └── nav.json
└── static/               # copied verbatim into out/
    └── style.css
```

- Only `pages/` is required. A directory containing `insular.json` **or** `pages/` is a site; `insular check` uses that to auto-detect.
- Where components live is a convention, not a rule. Imports are relative paths, so a component may sit anywhere. `components/` is what `insular new` scaffolds and what the docs use.
- Files under `pages/` other than `*.html`, `*.tsx`, and `<stem>.json` are ignored. Dotfiles are always ignored.
- When `<stem>.html` and `<stem>.tsx` both exist, `.html` wins with a stderr warning; sidecars match the chosen stem.
- Symlinks are not followed, which keeps builds free of cycles.

### 7.2 `insular.json`

```json
{
  "site": {
    "title": "Example",
    "base_url": "https://example.com"
  },
  "out": "dist",
  "layout": "base",
  "url_style": "pretty",
  "prop_check": "strict",
  "motion": { "styles": "stylesheet" }
}
```

| Key | Type | Default | Meaning |
|---|---|---|---|
| `site` | object | `{}` | Injected as the `site` prop on every page |
| `site.base_url` | string | `""` | Prefix for `page.url`; trailing slash trimmed |
| `out` | string | `"dist"` | Output directory, relative to the site root |
| `layout` | string or null | `null` | Default layout name for pages |
| `url_style` | `"pretty"` or `"file"` | `"pretty"` | Output path mapping (§7.6) |
| `prop_check` | `"strict"` or `"lenient"` | `"strict"` | Page prop validation (§7.7) |
| `motion.styles` | `"stylesheet"` or `"inline"` | `"stylesheet"` | Motion declaration delivery; `"inline"` is the explicit CSS-05 exception |

- Every key is optional. A missing `insular.json` is equivalent to `{}`.
- Unknown **top-level** keys are an error, so typos surface at build time. Keys inside `site` are arbitrary data.
- Validation collects every finding in one pass in deterministic key order and reports them together, naming each offending key: multiple unknown keys, invalid aliases, theme entries, and field values do not hide one another.
- String enums, not booleans: adding `url_style: "directory"` or another `motion.styles` delivery mode later is a variant, not a second flag.
- `out` must be relative, non-empty, free of `..`, and must not be the site root.
- `site` may hold any JSON. It is a prop, not a template.

### 7.3 Pages

- Every `.html` or `.tsx` file under `pages/` is a page. Nested directories are allowed and map into the URL. A `.tsx` page exports `definePage<Props>({ render, defaults?, document? })` from `@insular/runtime`; `defaults` is evaluated deterministically and merged below `site`/`data`/sidecar, `render` is lowered with the Rust-only TSX toolchain, and `document: true` prepends `<!doctype html>` and marks a full-document page. A fragment page whose render has an `<html>` root reports a located error asking for `document: true`. `.tsx` pages are stateless: `state`/`transitions`/`lifecycle`/`events` options are rejected with located diagnostics; interactive behavior belongs in island components.
- `pages/about.html` or `pages/about.tsx` may have `pages/about.json`: a JSON object whose keys are page props.
- A `*.json` under `pages/` with no matching `.html` or `.tsx` is an error (catches typos and half-renames).
- A page is parsed in **page mode**: it may import components and use every directive and interpolation, but `<slot>` is an error because a page has no caller.
- A page may be a fragment or a full document. A full-document page cannot use a layout (§7.5).
- Props visible to a page, lowest precedence first:
  1. `site` from `insular.json`
  2. one prop per `data/<stem>.json`, keyed by stem
  3. keys from the page sidecar
  4. `page`, injected last and not overridable
- `page` is `{ "path": "pages/about.html", "url": "https://example.com/about/" }` when `base_url` is set, and `{ "path": "pages/about.html", "url": "/about/" }` otherwise.
- `page.path` is relative to the site root, always `/`-separated.
- `page.url` is `site.base_url` (trailing slash trimmed) joined with the page path. An empty `base_url` yields a root-relative URL such as `/about/`. A base of `https://example.com/blog` yields `https://example.com/blog/about/`.
- Reserved prop names: `site` and `page`. A data stem or sidecar key with either name is an error.
- A sidecar that is not a JSON object is an error.

### 7.4 Data

- `data/<stem>.json` is exposed as the prop `<stem>` on every page and layout.
- `<stem>` must be a valid expression identifier: `[A-Za-z_][A-Za-z0-9_]*`. `data/my-posts.json` is an error; rename it to `my_posts.json`.
- Data is loaded once per build and may contain any JSON.
- Data props are **not** visible to components. A component sees only what it is passed: `<list items="{{ posts }}">`.
- A data stem that collides with a sidecar key is resolved by the precedence in §7.3, not an error.

### 7.5 Layouts

- `layouts/<name>.html` or `layouts/<name>.tsx` is a layout. `<name>` is the file stem; nested directories are not supported. When both formats exist, `.html` wins with a stderr warning. A `.tsx` layout exports `defineLayout<Props>({ render, document? })` and lowers `render`; `document: true` prepends `<!doctype html>`.
- Selection: the page sidecar's `"layout"` key wins, then the config `layout`, then no layout.
- `layout` is a reserved sidecar key: it is consumed for layout selection and is **not** a page prop.
- `"layout": null` in a sidecar opts that page out of the config default. An absent key inherits the default.
- The layout renders with the page's merged props plus `page`, so shared data such as nav menus is available in both.
- Page content fills the layout's default slot. A top-level `<template slot="name">` in the page fills the layout's named slot `name`; everything else fills the default slot. This is the ordinary component-slot machinery, so layout slot fallbacks work too. In TSX layouts `<slot>` and `<slot name="name">` use the same syntax, and TSX pages fill named slots with `<template slot="name">`.
- Layouts are parsed in **layout mode**: slots are allowed and imports are relative to the layout file.
- A layout may be a full document, which is the common case.
- A missing layout is a build error naming both the page and the expected path.
- Pages and layouts are stateless; imported components, islands, salt/bridge bindings, and motion work through the shared template pipeline. TSX page/layout sources never emit `out/tsx/` component artifacts.

### 7.6 URL mapping and output

`url_style: "pretty"` (default):

| Source | Output | URL |
|---|---|---|
| `pages/index.html` | `dist/index.html` | `/` |
| `pages/about.html` | `dist/about/index.html` | `/about/` |
| `pages/blog/post.html` | `dist/blog/post/index.html` | `/blog/post/` |
| `pages/404.html` | `dist/404.html` | `/404.html` |

`url_style: "file"`:

| Source | Output | URL |
|---|---|---|
| `pages/index.html` | `dist/index.html` | `/` |
| `pages/about.html` | `dist/about.html` | `/about.html` |
| `pages/blog/post.html` | `dist/blog/post.html` | `/blog/post.html` |
| `pages/404.html` | `dist/404.html` | `/404.html` |

- `404.html` keeps its filename in both styles so static hosts serve it as the not-found page.
- Two sources mapping to the same output file are a build error naming both, e.g. `pages/about.html` and `pages/about/index.html` under `"pretty"`.
- `static/**` is copied verbatim into `out/`, preserving structure. A static file colliding with a generated page is a build error naming both.
- Pages are written as UTF-8 exactly as rendered; no trailing newline is added.
- Traversal is sorted by path, so builds are reproducible.
- Every output path is validated to stay inside `out` before anything is written.

### 7.7 Prop checking

- `"strict"` (default): every prop root used by a page or its layout must exist in the merged bag. Each missing name produces one diagnostic naming the page and the expression's location.
- A key whose value is `null` counts as **supplied**. That is how optional props are expressed: put `"subtitle": null` in the sidecar, then `<h2 :if="subtitle">{{ subtitle }}</h2>`.
- `"lenient"`: missing props render as `Null` with no diagnostics, for drafting.
- Components invoked **inside** a page are always lenient. Strict checking covers page and layout expressions only; a component's props are runtime values.
- The check uses the analyzer's scopes, so `:each` bindings and slot-local names are never mistaken for page props.

### 7.8 Build cleanliness and safety

`insular build` cleans `out` by default. It **refuses to clean** (errors before touching any file) when:

- `out` resolves to the site root or to a parent of it;
- `out` resolves outside the site root;
- `out` contains a `.git` directory;
- `out` is the filesystem root or the user's home directory.

The CLI reads `HOME` once per invocation and passes it in `BuildOptions.home`;
the library never reads the environment during a build, and `home: None`
disables only the home-directory guard.

`--no-clean` skips removal and writes over existing files. `--out <dir>` overrides the config value and is subject to the same checks.

Analysis runs to completion before `out` is cleaned, so a template error leaves the previous site intact. A mid-build I/O failure can leave a partial tree; the next default build repairs it by cleaning.

### 7.9 Commands

```
insular new <dir>
insular check [dir]
insular build [dir] [--out <dir>] [--no-clean]
insular dev [dir] [--port 4000] [--open] [--no-serve]
insular gallery [components-dir] [--port 4002] [--open]
insular version
insular component <subcommand>
```

Component subcommands:

```
insular component generate <name> [--dir <components-dir>] [--flat] [--no-js] [--no-css] [--island] [--ts]
insular component package [components-dir/<name>] [--bump [<version>]]
insular component add <url-or-path-or-git-url> [--dir <components-dir>] [--as <name>]
    [--tag <tag>] [--branch <branch>] [--rev <sha>] [--path <path>]
insular component clone <url-or-path-or-git-url> [--dir <components-dir>] [--as <name>]
    [--tag <tag>] [--branch <branch>] [--rev <sha>] [--path <path>]
insular component update <path> [--version <version>] [--tag <tag>] [--branch <branch>]
    [--rev <sha>] [--path <path>] [--force] [--yes] [--dry-run]
insular component update --all [--force] [--yes] [--dry-run]
insular component downgrade <path> --version <version> [--force] [--yes] [--dry-run]
```

- `dir` defaults to `.` for `check`, `build`, and `dev`.
- `component generate` defaults to `./components` if it exists, otherwise the current directory.
- `check`: a site when `insular.json` or `pages/` exists, otherwise a component tree. Exit `0` clean, `1` on diagnostics.
- `build`: requires a site. Exit `0` on success, `1` on error.
- `dev`: build, serve `out/` on the port, watch `pages/`, `layouts/`, `content/`, `data/`, `components/`, `static/`, `insular.json`, and `DESIGN.md`; rebuild on change and reload the browser over SSE (`reload`), send build failures as the `build-error` event (never the reserved `error` event, which EventSource uses for transport failures) and successful rebuilds as `clear`. A build error renders as an overlay while the last good page stays visible; the overlay builds DOM nodes and sets the diagnostic text with `textContent`, so user-controlled template text is never parsed as HTML. With `--no-serve`, run only the initial build and the watch loop without binding a port or starting the HTTP server. The build-and-watch loop itself is `insular::dev::watch` in the `insular` crate (behind the `watch` feature, included by `site`), so embedders can consume `BuildEvent` outcomes in-process; the CLI only adds the HTTP server, SSE, and printing.
- `gallery`: the component gallery from §7.11. It does not need a site.
- `component package`: copies the current root files of a versioned component into `dist/v<version>/`, writes the version manifest with SHA-256 hashes, and updates the root `manifest.json` version. Run inside the component directory or pass the component path.
- `component add`: downloads a versioned component from a URL, local path, or git repository into the local `components/` tree, verifies file hashes, and skips overwriting when hashes match. The URL may end with `/v<version>` to pin a version; otherwise the root manifest's default version is used. For git sources, `--tag`, `--branch`, and `--rev` pin a ref and `--path` selects a subdirectory; the user's existing `git` CLI handles authentication.
- `component generate`: scaffolds a new directory component with `<name>.html`, `<name>.css`, `<name>.js`, `<name>.preview.json`, and `tests/default.test.json`. Use `--flat` for a flat component, `--no-js`/`--no-css` to skip those files, `--island` to generate a minimal island JS module, and `--ts` to emit TypeScript.

### 7.10 `insular new`

Scaffolds a minimal site:

```
insular.json
pages/index.html
pages/index.json
layouts/base.html
components/greeting.html
static/style.css
.gitignore          # dist/
README.md           # the three commands
```

- The generated site builds and serves with `insular build` and `insular dev`. No Rust code involved.
- No `build.rs` in v0.1; it arrives with the macro in 0.2.

### 7.11 `insular gallery`

- Component gallery: no site, no Rust build.
- Defaults to `./components` if it exists, otherwise the current directory.
- Serves an index of components grouped by directory, plus a detail page per component.
- Renders every preview variant: `<stem>.preview.json` is the default, and `<stem>.preview.<name>.json` renders additional named variants.
- Raw source view per component.
- Watches `.html` and `*.preview.json`; reloads via SSE.
- Shows diagnostics in the UI when a template fails to parse or a preview JSON file is unreadable, invalid JSON, or not a JSON object (the diagnostic names the file path).
- Does **not** execute arbitrary Rust or application logic.

Preview file format:

```json
{
  "user": { "id": 7, "name": "Ada" },
  "items": ["a", "b"]
}
```

Preview props are parsed with `insular_core::json`, the same zero-dependency parser used for site data and islands. There is one JSON implementation in the project, and it lives in the core (§7.4). Preview files must be JSON objects; an unreadable, invalid, or non-object preview file is reported in the gallery diagnostics with its path rather than rendered as empty props.

#### Directory components

A component may be a single `.html` file or a directory with the same name:

```
components/
├── button.html                 # flat component
├── button.preview.json
├── card/
│   ├── card.html               # directory component
│   ├── card.css                # optional component styles
│   ├── card.js                 # optional island module
│   └── card.preview.json
```

Rules:

- A directory component is recognized when `<name>/<name>.html` exists.
- Flat `<name>.html` takes precedence if both exist.
- Preview props live next to the template: `<name>.preview.json` or `<name>/<name>.preview.json`.
- `<name>.css` (flat or inside the directory) is served by `insular gallery` and copied to `out/islands/<name>.css` during a site build.
- `<name>.js` (flat or inside the directory) is copied to `out/islands/<name>.js`; it is the user-written island module.

### 7.12 Island client assets

For components marked with `:island="<name>"`, the build emits client-side assets under `out/islands/`:

- `out/islands/<name>.view.js` — generated from the component HTML by the JS view codegen.
- `out/islands/<name>.js` — the user-written island module, if present.
- `out/islands/<name>.css` — the user-written component styles, if present.

Pages that use the island receive:

- `<link rel="stylesheet" href="/islands/<name>.css">` in the `<head>`, if the CSS exists.
- `<script type="module" src="/islands/<name>.js"></script>` before `</body>`, if the JS exists.
- A small bootstrap script that imports `mountAll` from `/islands/island.js` and calls `mountAll()`.

The generated `view.js` is not checked into source; the HTML is the single source of truth for markup.

### 7.13 `insular component generate`

Scaffolds a new component with a working preview fixture and snapshot test.

Directory component (default):

```
components/<name>/
├── <name>.html
├── <name>.css
├── <name>.js
├── <name>.preview.json
└── tests/
    └── default.test.json
```

Flat component (`--flat`):

```
components/
├── <name>.html
├── <name>.css
├── <name>.js
├── <name>.preview.json
└── tests/
    └── <name>/
        └── default.test.json
```

Rules:

- `<name>` must not be empty, contain whitespace or path separators, start with `insular-`, or collide with a standard HTML element or reserved name (`slot`, `template`).
- `--no-js` skips the `.js` file; `--no-css` skips the `.css` file.
- `--island` creates a minimal island module (`export default { init: () => [{}, { tag: 'none' }] };`) and implies `--no-js` is not allowed.
- The command refuses to overwrite any existing file.
- The generated HTML uses a single `{{ message }}` prop; the preview and test fixtures supply it, so the component renders in the gallery and passes `insular test` after `--update`.

### 7.14 Pre-commit / CI recipe

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
insular check
insular build --out "$(mktemp -d)"
```

Encode this as `scripts/check.sh` and a pre-commit hook, per the styleguide rule that deterministic rules must be automated. Building to a temporary directory keeps CI from leaving `dist/` behind.

---

