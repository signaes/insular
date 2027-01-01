# Islands

Islands are components that hydrate in the browser. They are defined in HTML
and driven by a small Elm-style TypeScript runtime.

## When to use islands

Use an island when a component needs client-side state or event handling that
would be awkward to express with Salt. Examples: a counter, a validated form,
a tabs component that keeps state in the URL.

## Declaring an island

Mark a component invocation with `:island="name"`:

```html
<link rel="insular-import" href="{{ components('counter.html') }}">

<counter :island="page-counter" start="5"></counter>
```

The `:island` value (`page-counter`) becomes a unique instance name. The build
stamps the rendered root with:

```html
<div data-insular-island="page-counter" data-insular-props='{"start":5}'>
  ...
</div>
```

An island component must render at least one element root. A template whose
roots are only text, comments, or empty (for example a TSX `render` returning a
text-only or empty fragment) fails `insular check` and `insular build` with a
located diagnostic on the `:island` invocation. When an islanded component
renders multiple sibling roots, the server wraps them in
`<!--insular-island-->` / `<!--/insular-island-->` range markers and the client
runtime mounts the range as one island; see
[components](./components.md) for the range-root contract.

## Island module contract

A component can ship behavior as `components/counter/counter.js` or
`components/counter/counter.ts`. The module must export:

```typescript
export interface Model {}
export interface Msg {}

export const init = (props: Record<string, unknown>): [Model, IslandEvent[]] => ...
export const update = (msg: Msg, model: Model): [Model, IslandEvent[]] => ...
export const view = (model: Model, props: Record<string, unknown>): VNode => ...
export const listen? = (dispatch: Dispatch<Msg>) => (() => void) | void
```

`IslandEvent` is the Elm-style effect type. The runtime calls `init` on
hydration, `update` in response to messages, and `view` to produce a virtual DOM
that is diffed against the server-rendered HTML.

Handwritten island scripts (`.js`, `.ts`, and `.tsx`) are read as UTF-8 text
because TypeScript is compiled and runtime import specifiers are rewritten
before output. A script that is not valid UTF-8 fails the build with a located
`cannot read island JS` / `cannot read island TypeScript` /
`cannot read TSX island` diagnostic and emits no script; it is never copied
byte-for-byte. Component CSS and the built runtime modules are still copied as
raw bytes.

## Build output

For each unique island name the build emits:

```mermaid
flowchart LR
    html[components/counter/counter.html] --> view[out/islands/page-counter.view.js]
    ts[components/counter/counter.ts] --> js[out/islands/page-counter.js]
    css[components/counter/counter.css] --> hashed[out/islands/page-counter.<hash>.css]

    view --> page
    js --> page
    hashed --> page
```

The page links:

```html
<link rel="stylesheet" href="/islands/page-counter.<hash>.css">
<script type="module" src="/islands/page-counter.js" data-island="page-counter"></script>
<script type="module" src="/islands/page-counter.view.js"></script>
```

Motion components in island views follow the site `motion.styles` setting:
generated HTML island views pass `"inline"` to `motionVNode` in inline mode,
and TSX client modules/islands call `setMotionStyleMode("inline")`; stylesheet
mode uses the default client builder and matches the server's
`data-insular-motion-style` attribute. Bridge/SSR fragments swapped into a page
get their initial motion declarations applied inline by the runtime on mount,
so they start correctly even when the page's generated motion stylesheet has no
matching rule.

Island modules are planned from the union of islands rendered into the static
pages and islands declared anywhere in the analyzed page, layout, and component
template graph. An invocation behind `:if="false"` or a state that only becomes
true at runtime therefore still emits its module; only pages that render the
island at build time link its tags, and later client-side swaps can hydrate it.
`BuildReport.islands` reports the distinct emitted island count.

## Runtime modules and loading

The build transpiles and minifies the TypeScript runtime at Rust build time
(`crates/insular/build.rs`, using `oxc`; no Node build dependency). Generated
island views, TSX modules and island scripts import runtime symbols from direct
module files (`islands/vdom.js`, `islands/expr.js`, `islands/component.js`, …)
instead of the full barrel, and the page bootstrap imports `mountAll` from
`/islands/island.js`. A page fetches only the dependency closure of the modules
its islands use: a plain HTML island loads 7 runtime modules (29,231 B raw /
11,711 B gzip), and a TSX island with lifecycle, events and effects loads 10
(38,466 B raw / 15,392 B gzip). The complete `islands/runtime.js` barrel is
still emitted and mapped to `@insular/runtime` in the import map so hand-written
modules, host-rendered pages, gallery previews, and namespace/default imports
fall back to every runtime module (39,735 B raw / 15,981 B gzip). All module
files remain served from `/islands/`; only the import specifiers inside
generated modules change, and `scripts/usage-report.mjs` reports and budgets the
per-usage footprints.

## Browser baseline

The client runtime ships as native ES modules and requires ES2022
`Object.hasOwn` for prototype-safe lookups (state seeding, transition wrappers,
forwarded props and salt registries). Supported browsers are those with native
`Object.hasOwn` support (Chrome/Edge 93+, Firefox 92+, Safari 15.4+); no
polyfill is bundled. The runtime also relies on modern DOM APIs such as
`CustomEvent` and `Element.closest`.

## Hydration flow

```mermaid
sequenceDiagram
    participant Browser
    participant Runtime as insular runtime
    participant Island as counter.js
    participant View as counter.view.js

    Browser->>Runtime: DOMContentLoaded
    Runtime->>Runtime: find [data-insular-island]
    Runtime->>Island: init(props)
    Island-->>Runtime: model + events
    Runtime->>View: view(model, props)
    View-->>Runtime: VNode
    Runtime->>Runtime: diff + patch server HTML
    Runtime->>Island: listen(dispatch)
    Island-->>Runtime: unsubscribe
```

## Salt inside islands

Salt bindings can live inside island templates. They are emitted as data
attributes and handled by the salt runtime after hydration. The island's
`update` function receives salt events as messages if the runtime is configured
to forward them.

## Nested islands and swaps

An island owns its DOM subtree, so island roots nested inside another island
are not mounted independently. `mountAll` and `mountNew` skip any
`[data-insular-island]` root whose ancestor is already an island (including
wrapper-free `<!--insular-island-->` marker ranges). This applies both on the
initial scan and after salt or bridge swaps emit `insular:render`: new islands
injected inside an existing island subtree stay owned by the outer island, which
re-renders them through its own view, while roots inserted outside islands mount
normally on the next `mountNew` pass.

## Effect execution and cleanup

`IslandEvent` covers declarative effects too: `emit`, `broadcast`, `focus`
(optionally `select`), `scrollIntoView`, `after`, `animationend`, `request`,
`history` and `storage`. `createIsland` returns a cleanup function that detaches
listeners, intervals and pending effect timers/animation listeners; superseding
a transition (a state change or an event with effects) also clears pending
timers/listeners so stale follow-ups cannot fire, while no-op messages keep
them pending. Under reduced motion `after` and `animationend` dispatch through a
zero-delay timer instead of synchronously. Optional `mounted`/`updated`/
`unmounted` module hooks run after render and on destroy for generated TSX
island modules. The same executor and lifecycle
semantics run for `mountTsxComponent`/`autoMountTsxIslands` and the generated
island module path, so TSX components behave identically in static builds and
host-rendered pages. Cross-island communication uses the module-scoped
`subscribe`/`publish` channels (`broadcast` effect) instead of document-level
globals. See [components](./components.md#transition-effects) for the TSX
authoring surface, lifecycle hooks, delegated events and channels.
