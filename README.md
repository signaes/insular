# insular

An HTML and TSX component library for Rust.

> **Status: alpha / active development.** insular is still under active
> development and the first public releases are pre-release alpha versions.
> The API, template syntax, CLI surface, generated output, and configuration
> formats may change before 1.0. Pin exact versions and read the
> [changelog](./CHANGELOG.md) and release notes before upgrading.

- **v0.1**: static-site generator over `.html` pages, layouts, and components,
  plus a lightweight client runtime for islands and the `salt` sprinkle
  interactivity layer.
- **v0.2**: typed Rust builders compiled from the same templates, and the same
  components rendered from inside a Rust backend through `ViewEngine`.
- **Motion**: built-in declarative `<motion>` / `<Motion>` components with
  tween and spring transitions, gestures, enter/exit animations, SVG targets
  with stroke draw and motion-along-path presets, reduced-motion support,
  tree-shaken per-page motion bundles, and a generated per-page motion
  stylesheet (with an explicit inline opt-in); see
  [Declarative motion](./crates/insular-cli/docs/components.md#declarative-motion).
- **MDX interop**: `.mdx` content pages and `.md`/`.mdx` files imported as
  server-rendered components from HTML, markdown, and TSX; see
  [Components in markdown and MDX](./crates/insular-cli/docs/markdown.md).
- **Bridge**: partial navigation and server-rendered fragments with `:bridge`
  links/forms, Salt bridge actions, `:bridge-stream` SSE, and TSX bridge
  outcomes/effects; see
  [Bridge requests, fragments, and streams](./crates/insular-cli/docs/bridge.md).
- **Typed HTML props**: optional type-only `types.ts` / `<name>.types.ts`
  sidecars checked in templates, TSX child props, editor declarations, test
  fixtures, and versioned component packages; see
  [Typed prop sidecars](./crates/insular-cli/docs/components.md#typed-prop-sidecars-typests).
- **TSX pages and layouts**: author `pages/**/*.tsx` with `definePage` and
  `layouts/*.tsx` with `defineLayout`, alongside `.html`, `.md`, and `.mdx`;
  see [TSX pages and layouts](#tsx-pages-and-layouts).
- **TSX email**: static `.tsx` email templates and components with `defineEmail`
  and the `@insular/email` built-ins, rendered by `insular-email` or
  `insular email render`; `insular email types` generates authoring
  declarations; see [Email composition](./crates/insular-cli/docs/email.md).

## Documentation

For architecture diagrams, build-pipeline walkthroughs, and deep-dives into
islands, salt, bridge requests, ViewEngine, components in markdown/MDX, TSX
pages/layouts and email, the LSP, and component distribution, see the
[`docs/`](./crates/insular-cli/docs) directory.

## Quick start

Install the CLI from crates.io:

```sh
cargo install insular-cli --version 0.6.0-alpha.15
```

For a local checkout of this repository, use
`cargo install --path crates/insular-cli` instead.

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
- `insular build [dir] [--out <dir>] [--no-clean] [--dry-run]` — build a static
  site.
- `insular dev [dir] [--port <port>] [--open] [--no-serve]` — build, serve,
  and watch for changes with live reload. `--no-serve` runs only the build and
  watch loop without binding a port, for frameworks that serve their own app.
  If the watcher cannot start or watch a source path, the command reports the
  path and exits non-zero.
- `insular gallery [components-dir] [--port <port>] [--open]` — serve a gallery
  of standalone components with optional `.preview.json` props and named
  variants; malformed preview JSON is reported as a diagnostic with its path. If
  the watcher cannot start or watch the components directory, the command
  reports the path and exits non-zero.
- `insular test [components-dir] [--update] [--verify]` — run snapshot tests for
  components, comparing rendered HTML, generated JS views, and salt bundles to
  committed `.snapshot.{html,js,salt.js}` files.
- `insular status [dir]` — report project status: components, aliases, themes,
  lock file, and snapshots.
- `insular health [dir]` — run health checks: config, components, snapshots,
  lock file, and build readiness.
- `insular completions <shell>` — print a shell completion script for `bash`,
  `zsh`, `fish`, `powershell`, or `elvish`. Redirect the output to the
  appropriate completion directory for your shell.
- `insular docs [topic] [--list] [--search <term>]` — view embedded
  documentation. Run `insular docs --list` for available topics. Use
  `--search` to grep every topic for a term, so the docs are usable even
  without the repository source.
- `insular man [topic]` — print the full embedded manual, or a single
  chapter. This is the Unix-man-page equivalent of the docs viewer.
- `insular convert colors --to oklch [--write] <paths…>` — convert hex colors
  in CSS and `DESIGN.md` files to OKLCH, preserving the original hex in a
  comment. Use `--write` to apply changes; without it the command previews.
  Directory inputs are walked in sorted order so output and writes are
  deterministic.
- `insular email render <file> [--props <json>] [--out <file>]` — render an
  `.html` or static `.tsx` email template to email-client-safe HTML.
  `insular email types [--out <file>]` prints ambient TypeScript declarations
  for `@insular/email` TSX authoring. Requires the `email` feature:
  `cargo install insular-cli --version 0.6.0-alpha.15 --features email`.
- `insular lsp` — start the Language Server Protocol server over stdio
  (requires the `lsp` feature:
  `cargo install insular-cli --version 0.6.0-alpha.15 --features lsp`, or
  install `insular-lsp` directly).
- `insular version` — show the installed insular version.
- `insular component <subcommand>` — component lifecycle commands:
  - `insular component generate <name> [--dir <dir>] [--flat] [--no-js]
    [--no-css] [--island] [--ts] [--dry-run]` — scaffold a new component. Use
    `--ts` to emit a TypeScript sibling instead of JavaScript.
  - `insular component package [component-dir] [--bump [<version>]] [--dry-run]`
    — package a versioned component for distribution. Supports `.html`, `.tsx`,
    `.css`, and `.ts` (compiled to `.js`) component files.
  - `insular component add <url-or-path-or-git-url> [--dir <components-dir>]
    [--as <name>] [--tag <tag>] [--branch <branch>] [--rev <sha>]
    [--path <path>] [--dry-run]` — add a versioned component from a URL, local
    path, or git repository, including TSX components. Use `--as` to install it under a different local
    directory name. For git sources, use `--tag`, `--branch`, or `--rev` to pin
    a ref and `--path` to select a subdirectory inside the repository.
  - `insular component clone <url-or-path-or-git-url> [--dir <components-dir>]
    [--as <name>] [--tag <tag>] [--branch <branch>] [--rev <sha>]
    [--path <path>] [--dry-run]` — clone a versioned component into an editable
    local fork, including its `.tsx` source when present. Use `--as` to rename the fork, including its files and manifest.
  - `insular component update <path> [--version <version>] [--tag <tag>]
    [--branch <branch>] [--rev <sha>] [--path <path>] [--all] [--force]
    [--yes] [--dry-run]` — update an added component to the remote default
    version, or pin a version with `--version`. For git components, pin or
    change the tracked ref with `--tag`, `--branch`, or `--rev`. Use `--all` to
    update every added component; `--force` overwrites a version whose local
    hash differs from the remote.
  - `insular component downgrade <path> --version <version> [--force] [--yes]
    [--dry-run]` — downgrade an added component to an explicit older version.
    For git components use `--rev` instead of `--version`.

Most commands accept a global `--json` flag for machine-readable output, and
commands that mutate files accept `--dry-run` so agents and scripts can preview
changes before applying them.

### Shell completions

Generate and install completions for your shell:

```sh
insular completions bash > /usr/local/etc/bash_completion.d/insular
insular completions zsh > /usr/share/zsh/site-functions/_insular
insular completions fish > ~/.config/fish/completions/insular.fish
```

### Editor support (LSP)

Install the optional Language Server Protocol binary:

```sh
cargo install insular-cli --version 0.6.0-alpha.15 --features lsp
# or install the standalone server:
cargo install insular-lsp --version 0.6.0-alpha.15
```

Then configure your editor to run `insular lsp` for `html`, `markdown`/`mdx`,
and `tsx` files inside an insular project. The server communicates over stdio
and provides diagnostics, go-to-definition, autocomplete, and hover for insular
templates, TSX components, markdown/MDX content pages, and directives. It reads
`insular.json` through the same validated config parser as the build, so config
errors are reported as diagnostics naming the offending key.

## Site structure

A site is a directory with this layout:

```
my-site/
├── insular.json          # optional config
├── pages/                # one .html or .tsx per page
│   ├── index.html
│   └── about.html
├── layouts/              # optional layout wrappers (.html or .tsx)
│   └── base.html
├── components/           # reusable components, imported per page
│   ├── card.html         # flat component
│   └── card/             # directory component
│       ├── card.html
│       ├── card.css
│       ├── card.js       # or card.ts, compiled to card.js at build time
│       ├── card.preview.json
│       └── tests/
│           ├── default.test.json
│           └── default.snapshot.html
├── content/              # .md/.mdx pages rendered through a layout
│   ├── posts/
│   │   └── hello.md
│   └── guide.mdx
├── data/                 # JSON files exposed as props
│   └── nav.json
└── static/               # copied verbatim into the output
    └── style.css
```

Only `pages/` or `content/` is required. `insular.json` and every other
directory are optional.

### `insular.json`

```json
{
  "site": { "title": "My Site" },
  "out": "dist",
  "layout": "base",
  "url_style": "pretty",
  "prop_check": "strict",
  "markdown_output": false,
  "motion": { "styles": "stylesheet" }
}
```

| Key | Default | Meaning |
|---|---|---|
| `site` | `{}` | Injected as the `site` prop on every page. |
| `out` | `"dist"` | Output directory, relative to the site root. |
| `layout` | `null` | Default layout name for pages. |
| `url_style` | `"pretty"` | `"pretty"` (`/about/`) or `"file"` (`/about.html`). |
| `prop_check` | `"strict"` | `"strict"` reports unknown page props; `"lenient"` does not. |
| `theme` | `[]` | Array of CSS file paths linked into every page. |
| `aliases` | `{}` | Global component aliases, e.g. `{"shadcn-button": "components/shadcn/button"}`. |
| `markdown_output` | `false` | When `true`, also emits a `.md` companion for every HTML page. |
| `motion` | `{"styles":"stylesheet"}` | Motion style delivery: `"stylesheet"` emits generated per-page rules keyed by `data-insular-motion-style`; `"inline"` opts into inline motion styles (documented CSS-05 exception). |

Unknown top-level keys are errors, and validation collects every problem in one
pass in deterministic key order: several unknown keys, invalid aliases, theme
entries, or field values are all reported together, naming each offending key.

### Pages, sidecars, content, and data

- `pages/index.html` or `pages/index.tsx` becomes a page. Pages use `.tsx` with
  `definePage`; see [TSX pages and layouts](#tsx-pages-and-layouts).
- `pages/index.json` is the optional sidecar with page-specific props for both
  `.html` and `.tsx` pages, including dynamic `[param]` route sidecars.
- `content/posts/hello.md` (or `.mdx`) becomes a page rendered through the
  configured layout; markdown and MDX pages can import and use components like
  HTML pages, and `.md`/`.mdx` files can also be imported as components (see
  the [Components in markdown and MDX guide](./crates/insular-cli/docs/markdown.md)).
- `data/nav.json` is exposed as the `nav` prop on every page and layout.
- Props are merged: `definePage` defaults < `site` < `data/*` < sidecar <
  injected `page`.

The `page` prop is `{ "path": "pages/about.html", "url": "/about/" }`
(`pages/about.tsx` keeps its `.tsx` source path and maps to the same URL).

#### TSX pages and layouts

Underlying the site with TypeScript, a page is a `.tsx` file under `pages/`
exporting `definePage` from `@insular/runtime`:

```tsx
// pages/about.tsx
import { definePage } from "@insular/runtime";
import Counter from "../components/counter.tsx";

export type Props = { title: string; subtitle?: string };

const render = ({ props }: { props: Props }) => (
  <>
    <template slot="header"><strong>{props.title}</strong></template>
    <h1>{props.title}</h1>
    <p>{props.subtitle ?? "No subtitle"}</p>
    <Counter label="Clicks" island="counter" />
  </>
);

export const Page = definePage<Props>({
  defaults: { title: "Untitled", subtitle: null },
  render,
});
```

`export default definePage<Props>({ render })` is also accepted. `defaults`
is an evaluated static object (top-level constants and relative `.json`
imports work) kept at the lowest prop precedence, so `site`, `data/*`,
sidecars, and backend props override it. Sidecars use the same
`pages/<stem>.json` convention as HTML pages, and a dynamic
`pages/blog/[slug].tsx` uses `pages/blog/[slug].json` route entries exactly
like `[slug].html`.

Pages are fragments by default. A full-document page opts in explicitly:

```tsx
export const Page = definePage({ document: true, render: () => <html>…</html> });
```

`document: true` prepends `<!doctype html>` and marks the output as a full
document, which cannot be wrapped in a layout. A fragment page whose render
returns an `<html>` root reports a located error telling you to set
`document: true`.

Layouts are `.tsx` files under `layouts/` exporting `defineLayout`. They
receive the merged page props and use the ordinary slot syntax, including
named slots and fallbacks; pages fill named layout slots with top-level
`<template slot="name">` elements:

```tsx
// layouts/base.tsx
import { defineLayout } from "@insular/runtime";

export type Props = { title: string };

const render = ({ props }: { props: Props }) => (
  <html>
    <head><title>{props.title}</title></head>
    <body>
      <header><slot name="header"><span>Default</span></slot></header>
      <main><slot></slot></main>
    </body>
  </html>
);

export const Base = defineLayout<Props>({ render });
```

Imported components, `.html`/`.svg`/`.md`/`.mdx` components, islands (adding
`island="name"` to a TSX component), salt bindings, and `<Motion>` all lower
through the same template pipeline inside pages and layouts. Pages and layouts
are stateless: `state`, `transitions`, `lifecycle`, and `events` are rejected
with a located `file:line:col` diagnostic. Put interactive state and effects
in an island component and render it from the page or layout.

Discovery precedence is deterministic: when `pages/about.html` and
`pages/about.tsx` (or `layouts/base.html` and `layouts/base.tsx`) both exist,
the `.html` file wins and a warning is printed to stderr. Two sources that map
to the same output (for example `pages/same.tsx` and `content/same.md`) are
reported as an output collision before anything is written. Page and layout
TSX files are never compiled into `out/tsx/` component artifacts; only
`components/**/*.tsx` emits those.

The whole path is Rust-only: `insular check`, `insular build`, `insular test`,
`ViewEngine` (with the `site` feature), and the LSP lower, evaluate, and
type-check TSX pages and layouts with the bundled `oxc` crates. Diagnostics for
unsupported options, descriptor mismatches, invalid defaults, imports, and
render errors carry the TSX file and line/column. Generated authoring types
declare `definePage`, `defineLayout`, `PageDescriptor`, `LayoutDescriptor`,
`PageContext`, `LayoutContext`, `PageOptions`, and `LayoutOptions`, and the
generated `tsconfig.json` includes `pages/**/*.tsx` and `layouts/**/*.tsx`.

### Asset helpers

Use expression helpers to reference hashed assets and page URLs. Each takes a
single string path relative to the relevant root:

```html
<img src="{{ static('images/logo.png') }}">
<link rel="stylesheet" href="{{ components('button/button.css') }}">
<a href="{{ root('about') }}">About</a>
```

- `static(path)` — resolve a file under `static/` to its content-hashed URL.
- `components(path)` — resolve a file under `components/` to its content-hashed URL.
- `root(page)` — resolve a page path to its site URL (`about` → `/about/`).

Relative paths in Markdown images/links and image `src` attributes are also
rewritten automatically.

## Authoring components

Components are `.html`, `.svg`, or `.tsx` files. For `.html` and `.svg` components
the file stem becomes the tag name (`components/user-card.html` is used as
`<user-card>`). TSX components declare their tag name with the required static
`name` property in `defineComponent({ name: "user-card", ... })`; the name must be
non-empty, must not start or end with a hyphen, use only lowercase letters,
digits, and hyphens, and is also the emitted artifact stem,
so the source filename and tag can differ (keeping them aligned is recommended).
You can also group a component and its assets in a directory:

```
components/
├── card.html              # flat component
└── card/
    ├── card.html          # directory component
    ├── card.css
    ├── card.js            # or card.ts, compiled to JS at build time
    └── card.preview.json
```

Flat files take precedence if both exist. Directory components are the default
shape produced by `insular component generate`.

### TypeScript siblings

A component or island can ship behavior as TypeScript instead of JavaScript.
Name the sibling file `.ts` instead of `.js`:

```
components/card/
├── card.html
├── card.ts
└── card.css
```

`insular build` and `insular component package` transpile `.ts` to `.js` using
`oxc_transformer` before the browser sees it. If both `.ts` and `.js` siblings
exist, `.ts` wins and a warning is printed. Use `insular component generate card --ts`
to scaffold a TypeScript sibling.

### TSX components

A `.tsx` file under `pages/` can also be a page (`definePage`) and a `.tsx`
file under `layouts/` can be a layout (`defineLayout`); see
[TSX pages and layouts](#tsx-pages-and-layouts). A `.tsx` file under
`components/` is a component written as a declarative TSX module. Import the
runtime helpers explicitly from `@insular/runtime`:

```tsx
import { defineComponent, state } from "@insular/runtime";

type Props = { label: string };
type CounterState = { kind: "idle" } | { kind: "active"; count: number };

const counterState = state<CounterState>()({
  initial: { kind: "idle" },
  variants: [{ kind: "idle" }, { kind: "active", count: 0 }],
});

const transitions = {
  increment: ({ state }: { state: CounterState; event: Event }): CounterState =>
    state.kind === "active"
      ? { kind: "active", count: state.count + 1 }
      : { kind: "active", count: 1 },
};

const render = ({ props, state }: { props: Props; state: CounterState }) => (
  <div class="counter">
    <p>{props.label}</p>
    <button salt={{ click: "increment" }}>{state.kind === "active" ? state.count : 0}</button>
  </div>
);

export const Counter = defineComponent<Props, CounterState>({
  name: "counter",
  state: counterState,
  transitions,
  render,
});

export default Counter;
```

`state<State>()` declares the initial value and the state variants used by
`insular test` snapshots; both may reference top-level constants, relative
`.json` imports, and declarative expressions, evaluated deterministically in
Rust at build and test time. `defineComponent` receives the component name,
state, transition table, and render function. Transition handlers receive
`{ state, props, event, arg }` and return the next state, `{ state, effects }`
to run declarative effects after render, or `{ bridge: … }` / `{ bridge, effects }`
to emit a bridge navigation request. Effects cover focus/select, scroll into
view, follow-up actions after a timer or `animationend`, bridge form
submission with DOM swap and history, history push/replace, session/local
storage, custom events and cross-island channels (`focusOn`,
`scrollIntoView`, `after`, `animationEnd`, `request`/`submitForm`,
`historyPush`, `historyReplace`, `storageSet`, `storageRemove`, `emitEvent`,
`broadcast`). Components can also declare `lifecycle` hooks (`mount`, `updated`,
`unmount` with cleanup and `dispatch`) and an `events` map for delegated
drag/focus/scroll/custom events. Channels use `subscribe`/`publish` from the
runtime module, without document-level globals. Both static island modules and
host-mounted components run the same executor and lifecycle semantics; see the
components guide for the effect table, lifecycle and event declarations,
channels, stale-follow-up phase guards, and reduced-motion rules.

The `render` function is lowered to an Insular template at build time: props and
state interpolation, conditionals, `.map()` lists, fragments (`<>…</>`),
imported child components, `<slot>`, and `salt` / `bridge` attributes are
supported. Fragments render their children as siblings without a wrapper
element on the server and in the browser. Arbitrary JavaScript
in render position is rejected with a diagnostic; keep data shaping in the
component module and markup in JSX. Other project files import a `.tsx` child
with a normal default import and use it as a PascalCase JSX component.

The TSX toolchain is Rust-only: `insular check`, `insular build`, `insular test`,
and the LSP run the bundled `oxc` lowering, a semantic type-check pass, and a
deterministic evaluator without Node.js, Deno, `npm`, `tsc`, or `node_modules`
on `PATH`. Imports must be `@insular/runtime` or relative files inside the site
(`.ts`, `.tsx`, `.json`, `.html`, `.svg`, `.md`, `.mdx`, `.js`); bare package
specifiers, `node_modules`, URLs, absolute paths, and unsupported extensions
fail with a located diagnostic. The semantic pass checks module resolution,
runtime export names, `Props`, state initial/variants and discriminant
coverage, transition
return types, and render component tags/child props (see the components guide).

Add `island="name"` to a component invocation when a TSX component needs its
transitions in the browser:

```tsx
<Counter label="Clicks" island="counter" />
```

The build emits an island module for the component, hydrates the component root
in place, and delegates `click`, `input`, `change`, `keydown`, and `submit` salt
bindings to its transitions. Those salt-owned event names are reserved and are
rejected in `events`; use a salt binding or a custom event name for delegated
listeners. Native events never populate `arg`; only a `CustomEvent`'s `detail`
is passed.

An islanded component can receive explicit server state from the page (for
example `state="{{ state }}"`). The server renders with the explicit `state`
prop when present and otherwise with `state.initial`, and serializes the
effective state under the reserved `state` entry in `data-insular-props`. The
client seeds the island model from that entry and falls back to `state.initial`
when it is absent, so hydration uses the same state that produced the server
markup. `state` is reserved for components that declare a TSX state spec: stateful
components receive the other prop entries as user props, and later `state` prop
changes do not replace the mounted instance state. Stateless components,
including compiled HTML/SVG children, keep `state` as a normal template prop
matching the server renderer. Host-mounted TSX roots are discovered by
`autoMountTsxIslands` from `data-insular-component="<name>"`; props come from
`data-insular-props`
with `data-props` only as the fallback for an absent or empty attribute, and
malformed props are logged and skipped. The browser runtime requires ES2022
`Object.hasOwn` and native ES modules (no polyfill).

#### Authoring types

`insular check` and non-dry-run `insular build` generate `.insular/runtime.d.ts`
and `.insular/components.d.ts` in the site root and create a `tsconfig.json` with
the `@insular/runtime` path mapping when the site has none (an existing
`tsconfig.json` is left untouched). Editors use that config to type-check
`state`, `defineComponent`, `definePage`, `defineLayout`, their page/layout
descriptor types, transition effects and their constructors, lifecycle hooks,
event declarations, channels (`subscribe`, `publish`, `broadcast`), JSX
elements, fragments (`h.fragment`), and `.html` component imports. The
generated `tsconfig.json` includes `components/**/*.tsx`, `pages/**/*.tsx`, and
`layouts/**/*.tsx`. `insular check` and the LSP also enforce the Insular TSX contract with
the Rust semantic pass, so no `tsc` or `npm` is needed for checking. The browser
resolves the same `@insular/runtime` specifier through the page import map.

Email templates can also be authored in TSX using the static `defineEmail`
contract from `@insular/email`; built-in email components render their inline
styles from a named color/spacing/type token table; see the email guide in
`crates/insular-cli/docs/email.md` (`insular docs email`).

### Component config and CSS scoping

A directory component can carry a config file named after the component:

```
components/card/
├── card.html
├── card.css
└── card.config.json
```

`card.config.json`:

```json
{ "css": { "scope": "local" } }
```

The config file is optional; when it is absent the component uses the default
global scope. Only the keys above are accepted: `css` must be an object,
`css.scope` must be `"local"` or `"global"`, and unknown keys, wrong value
types, unknown scope values, malformed JSON, or unreadable config files are
reported as located diagnostics (`path:line:column`) naming the config file
instead of silently falling back to global scope. Every finding in the file is
reported in one pass.

When `css.scope` is `"local"`, every root element of the rendered component
gets `data-insular-component="card"` and a stable scope class. Every selector in
`card.css` is then prefixed with that scope class, so the styles only apply
inside this component. Top-level rules inside `@media`, `@supports`,
`@container`, and `@layer` are scoped too; nested rules and at-rules like
`@keyframes` are left untouched.

Use local scoping when a component has concrete selectors that should not leak
to siblings, or when vendoring third-party components. Keep the default global
scope for token-driven design systems.

See [`docs/components.md`](./crates/insular-cli/docs/components.md) for the full component model.

### Imports

A component must be imported before it can be used:

```html
<link rel="insular-import" href="../components/greeting.html">

<greeting name="Insular"></greeting>
```

Directory imports work too:

```html
<link rel="insular-import" href="../components/card">

<card title="Hello"></card>
```

Imports are file-scoped and non-transitive. Only explicitly imported stems are
components; everything else is literal HTML.

Prefer the build-time path helper so the import does not depend on the file's
depth (pages, layouts, components, and markdown content pages all resolve it):

```html
<link rel="insular-import" href="{{ components('greeting.html') }}">
```

`{{ components('...') }}` resolves against the site's `components/` directory
or an alias name from `insular.json`; the relative form above still works.

Markdown and MDX content documents under `content/` can be imported with the
matching helper:

```html
<link rel="insular-import" href="{{ content('guide.md') }}" as="guide">

<guide title="Getting started"></guide>
```

`{{ content('...') }}` resolves `.md` and `.mdx` documents against the site's
`content/` directory (or an alias name), independent of the importing file's
depth; other extensions and paths that leave the content root are errors.

Markdown and MDX documents can be imported as components too; their content is
server-rendered and a `.mdx` component accepts props, slots, and frontmatter
defaults:

```html
<link rel="insular-import" href="../components/guide.mdx">

<guide title="Getting started"></guide>
```

MDX files can import from the site's `components/` root independent of their
own location with `import Card from "@insular/components/card.html";` (also
valid for `.svg`, `.tsx`, `.md`, `.mdx` targets and nested paths). They can
also import content documents from the site's `content/` root with
`import Guide from "@insular/content/guide.md";` (`.md` and `.mdx` targets
only, nested paths allowed).

TSX components import `.md`/`.mdx` files with a default import and use the
local name as a PascalCase tag (see the [Components in markdown and MDX
guide](./crates/insular-cli/docs/markdown.md#markdown-and-mdx-as-components)).

Use the `as` attribute to rename the tag when two imports would otherwise
collide, or when a nested path produces an unwieldy default tag:

```html
<link rel="insular-import" href="../components/about/team.html" as="about-team">

<about-team></about-team>
```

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

#### Typed props with a `types.ts` sidecar

An HTML component can opt into typed props with a type-only sidecar beside
`<name>.html`: `<name>.types.ts` for a flat component, or `types.ts` inside a
directory component.

```ts
// components/greeting/types.ts
export type Props = {
  name: string;
  tone?: "neutral" | "accent";
};
```

With a valid sidecar, `insular check`/`build` reports missing or unknown props
and static literal violations at the invocation, TSX imports of the component
are checked against `Props` and get a generated editor declaration, and
`insular test` validates fixture props before rendering. Absent sidecars stay
permissive; sidecars are packaged, cloned, hashed, and verified with versioned
components. See the
[typed prop sidecar guide](./crates/insular-cli/docs/components.md#typed-prop-sidecars-typests).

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
| `:html` | `<div :html="trusted"></div>` | Replaces children with raw HTML. |
| `:island` | `<card :island="user-card">` | Stamps `data-insular-island` and `data-insular-props` for JS hydration. |
| `:version` | `<button :version="2.0.0">` | Uses a pinned version of a versioned component. |
| `:bridge` | `<a href="/about" :bridge>` | Turns the link/form into a bridge request (link or form only); see the [Bridge guide](./crates/insular-cli/docs/bridge.md). |
| `:bridge-stream` | `<div :bridge-stream="/events">` | Enables Server-Sent Events on the element. |

`:each` also supports an index: `:each="(item, i) in items"`.

### Interpolation

Use `{{ expression }}` in text nodes and attribute values:

```html
<h1>{{ title }}</h1>
<a href="/users/{{ user.id }}">Profile</a>
```

Values are HTML-escaped by default. Use `:html` for raw output.

### Layouts

A layout wraps a page. Layouts may be `layouts/<name>.html` or
`layouts/<name>.tsx` (using `defineLayout`; see
[TSX pages and layouts](#tsx-pages-and-layouts)). The page's content fills the
layout's default slot:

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

A full-document page (`<!DOCTYPE html>` in HTML, or `definePage({ document: true })`
in TSX) cannot use a layout.

## Design-system theming and white-labeling

Insular uses a three-layer token model so components can be shared across
projects while each site controls the final look.

- **Primitive tokens** live in the site: `--color-action-primary`,
  `--spacing-md`, `--radius-md`, etc.
- **Semantic tokens** also live in the site and map primitives to meaning:
  `--color-text-primary`, `--color-surface-primary`, `--color-border`, etc.
- **Component tokens** live in each component and fall back to semantic tokens.

`insular component generate card` emits CSS like:

```css
.card {
  color: var(--card-color, var(--color-text-primary));
  background-color: var(--card-bg, var(--color-surface-primary));
  border: 1px solid var(--card-border-color, var(--color-border));
  border-radius: var(--card-radius, var(--radius-md));
  padding: var(--card-padding, var(--spacing-md));
  font-size: var(--card-font-size, var(--font-size-md));
}
```

### Tokens from `DESIGN.md`

Place a single `DESIGN.md` at the site root (or point to it with
`insular.json`'s `"design": { "system": "path/to/DESIGN.md" }`). Its YAML
front matter becomes CSS custom properties in `out/insular-tokens.css`, linked
before any theme files:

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
components:
  button-primary:
    backgroundColor: '{colors.primary}'
    textColor: '#FFFFFF'
---

# Design system
```

This generates:

```css
:root {
  --color-primary: #1A1C2E;
  --color-secondary: #6C7278;
  --color-gray-100: #f8f9fa;
  --color-gray-900: #212529;
  --spacing-md: 1rem;
  --spacing-lg: 2rem;
  --radius-md: 0.5rem;
  --typography-body-md-font-family: 'Public Sans', ...;
  --typography-body-md-font-size: 1rem;
  --typography-body-md-font-weight: 400;
  --typography-body-md-line-height: 1.5;
  --typography-body-md-letter-spacing: normal;
  --component-button-primary-background-color: var(--color-primary);
  --component-button-primary-text-color: #FFFFFF;
}
```

Token references like `{colors.primary}` are resolved to `var(--color-primary)`.
If you also declare tokens in `insular.json`'s `css.tokens`, those are layered
before `DESIGN.md` so `DESIGN.md` can override or extend them.

### Converting hex colors to OKLCH

Convert hex colors in CSS and `DESIGN.md` files to OKLCH while keeping the
original hex in a comment:

```sh
insular convert colors --to oklch style.css DESIGN.md
# preview changes, then apply:
insular convert colors --to oklch --write style.css DESIGN.md
```

A site defines the semantic layer in a theme file:

```css
/* themes/acme.css */
:root {
  --color-text-primary: #212529;
  --color-surface-primary: #ffffff;
  --color-border: #dee2e6;
  --spacing-md: 1rem;
  --radius-md: 0.5rem;
  --font-size-md: 1rem;
}
```

Link the theme into every page from `insular.json`:

```json
{
  "theme": ["themes/acme.css"]
}
```

To white-label the same components for another brand, create a second theme
file and swap the config:

```css
/* themes/brand-b.css */
:root {
  --color-text-primary: #f8f9fa;
  --color-surface-primary: #0f172a;
  --color-border: #334155;
  --spacing-md: 1.25rem;
  --radius-md: 0.25rem;
  --font-size-md: 0.9375rem;
}
```

Per-component overrides are still possible by defining the component token
anywhere after the theme link:

```css
.card {
  --card-radius: 1rem;
}
```

The component gallery also supports theme switching. Place theme CSS files in
`themes/` next to the components directory and the toolbar will appear on each
component preview page, setting `data-theme` and linking the selected file.

## Expressions

The expression language is intentionally small:

```
literal | path | !expr | expr && expr | expr || expr
| expr == expr | expr != expr | expr < expr | …
| expr ?? expr
```

- Literals: strings, numbers, `true`, `false`, `null`. Integer literals must
  fit in a signed 64-bit integer and floats must be finite; overflowing or
  unparsable numeric literals are reported as errors instead of becoming zero.
- Paths: `user.name`, `items.0.label`.
- `??` returns the right side when the left is `null`.
- Missing paths evaluate to `null` instead of erroring.

## Islands and client-side interactivity

### Islands

Mark a component invocation as an island to hydrate it in the browser:

```html
<card :island="user-card" user="{{ user }}"></card>
```

If `components/card/card.js` or `components/card/card.ts` exists, the build
emits `out/islands/user-card.js` (compiling TypeScript on the fly),
`out/islands/user-card.view.js` (generated from the template), and links the
runtime. The JS module exports an Elm-style `init`, `update`, `view`, and
optional `listen`/`subscriptions`. The browser runtime requires native ES modules
and ES2022 `Object.hasOwn` (Chrome/Edge 93+, Firefox 92+, Safari 15.4+); no
polyfill is bundled.

### Salt

For lightweight interactions without a full island, use `salt` attributes on
any element:

```html
<button @click="toggle('.menu', 'open')">
  Toggle menu
</button>
<div class="menu">…</div>
```

Salt actions include `toggle`, `toggle-exclusive`, `show`, `hide`, `add-class`,
`remove-class`, `set-attr`, `set-url`, and `send`. The `send(selector, kind, ...payload)` action dispatches a custom event
`Insular.salt:{kind}` with `{kind, payload: [...]}` to the matched elements;
other salt handlers can listen for those events.

Bridge actions (`get`, `post`, `request`, and the component-fragment
shortcuts `get.component`, `post.component`, `put.component`) fetch HTML from
the server and swap the response into a target. Use them in salt bindings or
mark an anchor or form with `:bridge` so normal navigation submits via fetch
instead:

```html
<a href="/about" :bridge>About</a>

<button @click="get('/about', '.content', 'innerHTML')">Load about</button>
<div class="content">…</div>
```

`request(config)` accepts an object with `method`, `url`, `headers`, `body`,
`target`, and `swap`. All bridge requests send the `X-Insular-Bridge: 1` header
so backends can optimize insular-specific responses.

For server-sent events, use `:bridge-stream`:

```html
<div :bridge-stream="/events">Waiting for events…</div>
```

Selectors can be scoped relative to the triggering element with
`scope(kind, selector?)`. Available scopes are `scope('parent')`,
`scope('siblings', selector)`, `scope('children', selector)`, and
`scope('closest', selector)`:

```html
<button @click="toggle(scope('parent', '.menu'), 'open')">
  Open parent menu
</button>
```

Keyboard events support filters: `@keydown[esc]`, `@keydown[ctrl, s]`. Add
behavior modifiers as separate attributes: `@click.prevent-default`,
`@click.stop-propagation`, `@click.stop-immediate-propagation`. A binding with
only modifiers and no action is valid.

Every Salt action validates its parsed arguments at the runtime boundary: an
invalid binding logs one `insular: <action>: ...` error naming the action and
every bad argument, and performs no DOM mutation, fetch, or event dispatch.

The build emits a tree-shaken `salt-<hash>.js` bundle containing only the
features used on that page.

### Bridge

Bridge requests fetch server-rendered fragments and swap them into a target
without a full page reload. Mark an anchor or form with `:bridge`, use Salt
bridge actions (`get`, `post`, `request`, and the `.component`
shortcuts), or stream server-sent fragments with `:bridge-stream`. Every bridge
request sends `X-Insular-Bridge: 1`; component-fragment requests also send
`X-Insular-Component: true` so backends using `ViewEngine` can return fragment
HTML.

```html
<a href="/about" :bridge='{"target":"#main","history":"push"}'>About</a>

<button @click="get.component('/card', '.slot', 'innerHTML')">
  Load card
</button>
```

Swapped content dispatches `insular:render` so islands, salt, and motion remount;
failed requests dispatch `insular:bridge-error` and leave the target/URL
unchanged. See [Bridge requests, fragments, and streams](./crates/insular-cli/docs/bridge.md)
for the full guide, including SSE payloads, TSX bridge outcomes/effects, and
Rust backend integration.

## Snapshot testing

Components can carry their own fixtures:

```
components/button/
├── button.html
└── tests/
    ├── default.test.json
    └── default.snapshot.html
```

`default.test.json`:

```json
{
  "props": { "label": "Click me" }
}
```

Run `insular test --update` to generate missing snapshots, then `insular test`
to verify them. Fixtures can also opt into JS view snapshots with `"js": true`
and salt bundle snapshots are generated automatically when a fixture uses salt
bindings. If a snapshot cannot be written (for example, a read-only directory,
a path blocked by a directory, or a full disk), `insular test` reports a failure
naming the snapshot path and exits non-zero instead of claiming the snapshot
was created.

## Versioned components

A component can be versioned so multiple releases coexist:

```
components/button/
├── manifest.json          # { "name": "button", "version": "1.0.0" }
├── button.html            # current development source (or button.tsx)
├── button.css
├── button.js              # or button.ts; package compiles TS to JS
└── dist/
    └── v1.0.0/
        ├── manifest.json  # includes SHA-256 hashes
        ├── button.html    # or button.tsx
        ├── button.css
        └── button.js
```

Use `insular component package` inside `components/button/` to publish a version,
`insular component add https://example.com/components/button` to vendor it into
another project, `insular component clone` to fork it locally for editing, and
`insular component update button` to pull in the latest default version later.
`insular component downgrade button --version 1.0.0` moves back to an older
version. Hashes are verified on every add, update, and downgrade.

Components can also be installed from git repositories, which is useful for
private component libraries:

```sh
insular component add git@github.com:acme/ui.git --path packages/button --tag v1.2.0
```

insular shells out to your existing `git` CLI, so authentication works through
your SSH agent or git credential helpers. `--branch`, `--tag`, and `--rev` pin
the ref; `update` re-clones that ref and only writes changes when the commit
SHA changes.

If the vendored component's name collides with a local component, install it
under a different local name:

```sh
insular component add https://example.com/components/button --as shadcn-button
```

This creates `components/shadcn-button/` while preserving the original manifest
name. The imported tag can then be renamed with the `as` attribute if desired:

```html
<link rel="insular-import" href="../components/shadcn-button" as="ui-button">
```

TSX components are distributed the same way. `insular component package` copies
`<name>.tsx` (alongside `.html`/`.css` when present) into `dist/v<version>/` with
hashes, `insular component add` installs it from a URL, local path, or git
repository, and `insular component clone` writes the editable `<name>.tsx` fork
(renaming it with `--as`). Versioned TSX components render through their
precompiled template and support both the default manifest version and
`:version`.

## Using as a Rust library

`insular-core` has no third-party dependencies. `insular` uses `oxc_*` crates
for TypeScript-to-JavaScript compilation and can be used from other Rust
projects.

### Static site builds

```toml
[dependencies]
insular = "0.6.0-alpha.15"
```

For a local checkout of this repository, use
`insular = { path = "path/to/crates/insular" }` instead.

`insular` has two default features:

| Feature | Default | What it enables |
| --- | --- | --- |
| `site` | yes | The static-site pipeline behind `Site` and `BuildOptions`: markdown and MDX content pages (`pulldown-cmark` plus the Rust MDX lowerer), Rust-only TSX compilation/evaluation/type-checking (`oxc_*`), image optimization (`image`, `ravif`), and CSS URL rewriting. With `default-features = false` the crate builds `ViewEngine`, `Template`, the render metadata helpers (`view_engine::metadata_from_nodes` / `metadata_from_html`), the `salt_assets` bundle helpers, and the `mrk` re-exports; markdown content pages then report that they need the feature. |
| `macros` | yes | The `components!` proc macro from `insular-macros`. |

`insular-core` has no features and no third-party dependencies.

```rust
use insular::{Site, BuildOptions};

let site = Site::load(std::path::Path::new("my-site"))?;
site.build(&BuildOptions { out: None, clean: true, ..Default::default() })?;
```

### Backend rendering with `ViewEngine`

`ViewEngine` lets a Rust backend render the same HTML components and pages at
request time. It is framework-neutral: it returns HTML strings or
`Vec<mrk::Node>`, leaving HTTP responses and asset serving to the caller.

```rust
use insular::{Value, ViewEngine};
use std::collections::BTreeMap;

let engine = ViewEngine::load(std::path::Path::new("my-site"))?;

let mut props = BTreeMap::new();
props.insert("title".to_string(), Value::from("Hello"));

let html = engine.render_page("about", &props, None)?;
```

- `render(tag, props)` renders a component by tag name.
- `render_page(name, props, layout)` renders a page through a layout.
  - `None` uses the default layout from `insular.json`.
  - `Some(Some("name"))` forces a specific layout.
  - `Some(None)` disables the layout.
- `render_content(name, props, layout)` renders a markdown page from
  `content/`. Frontmatter and the optional `content/<name>.json` sidecar are
  merged into props. The rendered body fills the layout's default slot; the
  raw HTML and markdown are also available as `page.content` and
  `page.markdown`.
- `render_file(path, props)` renders an arbitrary template file.
- `component_assets(tag)` returns the co-located CSS and JS paths for a
  component, with helpers to build `<link>` and `<script type="module">` tags.

For pages and components that use islands or salt, the `*_with_metadata`
variants also return a `RenderMetadata` bag:

```rust
let (html, meta) = engine.render_page_with_metadata("demo", &props, None)?;

for name in &meta.islands {
    // /islands/{name}.view.js  -> engine.island_view_js(name)
    // /islands/{name}.js       -> engine.island_assets(name).js
    // /islands/{name}.css      -> engine.island_assets(name).css
}

if !meta.salt.is_empty() {
    let name = insular::salt_assets::bundle_name(&meta.salt); // salt-<hash>.js
    let bundle = engine.salt_bundle(&meta.salt);
    // serve at /salt/{name} and inject with insular::salt_assets::inject_salt_script
}
```

`RenderMetadata` also reports motion features under `meta.motion`;
`engine.motion_bundle(&meta.motion)` returns the tree-shaken
`motion-<hash>.js` body for pages with motion. In the default stylesheet mode
`ViewEngine` page/content/file rendering injects a per-response
`<style data-insular-motion-rules>` block from the rendered motion elements.

`insular::view_engine::metadata_from_nodes` and `metadata_from_html` derive the
same `RenderMetadata` from a `mrk::Node` tree or rendered HTML without
`ViewEngine`, and `insular::salt_assets` / `insular::motion_assets` expose the
same scanners, bundle names (`salt-<hash>.js`, `motion-<hash>.js`), tree-shaken
bundle bodies, and HTML/node script and style injectors the static build uses.
All of these work with `default-features = false` (no `site` feature), so a host
rendering templates itself can ship the identical client runtime.
`inject_salt_script_nodes` appends the `<script type="module" ...>` element at
the end of the first `<body>` in a node tree, and an empty usage produces an
empty bundle and no tag.

`render_page` and `render_content` both inject `site`, `data/*`, and
`collections` into the props bag, so the same templates work in a backend as
in a static site.

For htmx-style partials, a salt bridge request can include the header
`X-Insular-Component: true`. The backend endpoint then returns a component
fragment (`engine.render(...)`) instead of a full page. Use the
`get.component(url, target?, swap?)` action as a shortcut.

See `examples/backend-axum` for a complete Axum server that serves pages,
island runtime modules, generated view modules, salt bundles, and component
fragment responses.

### Typed builders (v0.2)

With the `macros` feature you can compile templates into typed builders:

```toml
[dependencies]
insular = { version = "0.6.0-alpha.15", features = ["macros"] }
```

```rust
insular::components!("components" as ui);

let html = ui::Greeting::new().name("Insular").render();
```

## Worked examples

- `examples/site` — a complete static site with layouts, data, components,
  slots, `:each`, and `:island`.
- `examples/gallery` — a component gallery with salt interactions (switch,
  checkbox, dialog, bridge, scope) and preview variants.
- `examples/app` — a Rust binary that renders components with the 0.2
  `components!` macro.
- `examples/backend-axum` — an Axum server that renders insular pages and
  components at request time through `ViewEngine`, serves island runtime/view
  assets and salt bundles, and supports `X-Insular-Component` fragment responses.

Build the site example:

```sh
insular build examples/site
```

Serve the gallery example:

```sh
insular gallery examples/gallery --open
```

Run the backend example:

```sh
cd examples/backend-axum
cargo run
```

## Repository structure

- `crates/insular-core` — `Value`, analyzer, and interpreter.
- `crates/insular` — facade, site model, and `ViewEngine`.
- `crates/insular-macros` — the `components!` macro (0.2).
- `crates/insular-cli` — `insular` binary.
- `crates/insular-email` — email-safe HTML rendering.
- `crates/insular-lsp` — `insular-lsp` Language Server Protocol binary (optional, separate install).
- `crates/insular/js/runtime` — TypeScript island runtime (embedded in the `insular` crate).
- `crates/insular/js/salt` — TypeScript salt interactivity layer (embedded in the `insular` crate).
- `examples/site`, `examples/gallery`, `examples/app`, `examples/backend-axum`.

## License

MIT
