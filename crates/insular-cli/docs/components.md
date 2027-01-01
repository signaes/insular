# Components

Components in insular are `.html`, `.svg`, or `.tsx` files. For `.html`, `.svg`,
and directory components the file or directory stem becomes the tag name:
`components/card.html` or `components/card/card.html` is used as `<card>`. TSX
components declare their tag name with the required static `name` property on
`defineComponent`:

```tsx
// components/counter.tsx
export const Counter = defineComponent({
  name: "counter-card",
  transitions: {},
  render,
});
```

The manifest `name` is the tag (`<counter-card>`) and the emitted artifact stem;
the source filename only locates the module, so the filename and `name` can
differ. Names must be non-empty, must not start or end with a hyphen, and may use
lowercase ASCII letters, digits, or hyphens (anything else is rejected with a
manifest diagnostic); duplicate names are errors unless versioned. You can
also group a component and its assets in a directory.

## Flat and directory components

```
components/
├── card.html              # flat component
├── icon.svg               # flat SVG component
└── card/                  # directory component
    ├── card.html
    ├── card.css
    ├── card.js            # or card.ts, compiled to JS at build time
    ├── types.ts           # optional type-only Props sidecar
    ├── card.preview.json
    └── tests/
        ├── default.test.json
        └── default.snapshot.html
```

Flat files take precedence if both exist. Directory components are the default
shape produced by `insular component generate`.

## SVG components

An `.svg` file under `components/` is a component just like an `.html` file:
import it with `<link rel="insular-import" href="{{ components('icons/arrow.svg') }}">`
(relative paths and aliases work too) and invoke it as `<arrow>`. The file stem
becomes the tag name unless `as=` renames it.

An SVG component body is an ordinary component template analyzed with the same
analyzer as `.html` components. Props, `{{ … }}` interpolation in text and
attributes, `:if` / `:else`, `:each`, forwarded attributes, and the
`data-insular-component` stamp all work inside the `<svg>` body.

- **Single root:** the file must parse with exactly one root element, and that
  root must be `<svg>`. A parse error, multiple roots, or a different root
  element is a diagnostic naming the file and tag.
- **SVG names:** element and attribute casing is preserved (`viewBox`,
  `linearGradient`, `clipPath`, `stroke-width`, camelCase element names), and
  empty elements render as SVG paired tags, not HTML void tags.
- **Design-tool exports:** a leading `<?xml …?>` prolog, DOCTYPE/comment header,
  BOM, and `xmlns` attributes are accepted, so the root renders unmodified when
  the file contains no template syntax.
- **Forwarded attributes:** forwarded attributes merge onto the root `<svg>`
  the same way as for HTML components — `class` and `style` append, and `id`,
  `data-*`, `aria-*` and other forwarded attributes replace.
- **Precedence:** when both `<name>.html` and `<name>.svg` exist, the `.html`
  component wins and a warning is printed to stderr (same pattern as `.ts` over
  `.js`).

## Co-located assets

A directory component can ship CSS, JavaScript or TypeScript, preview variants,
and snapshot fixtures next to its template:

| File | Purpose |
|---|---|
| `card.css` | Styles linked when the component is used on a page. |
| `card.js` / `card.ts` | Behavior for the component or its island runtime. |
| `types.ts` | Optional type-only `Props` sidecar for HTML components. |
| `card.preview.json` | Props for the gallery preview page; must be a JSON object. |
| `tests/*.test.json` | Snapshot-test fixtures. |
| `tests/*.snapshot.html` | Committed rendering snapshots. |

Preview props files are `<name>.preview.json` (default variant) and
`<name>.preview.<variant>.json` (named variants). A missing preview file is
fine; an unreadable file, invalid JSON, or a non-object root is reported as a
gallery diagnostic naming the file instead of rendering empty props.

TypeScript siblings are transpiled to JavaScript at build time. If both `.js`
and `.ts` exist, `.ts` wins and a warning is printed.

`insular test` compares each fixture against its snapshot files. Missing
snapshots are created automatically, `--verify` fails instead of creating them,
and `--update` overwrites stale snapshots. If a snapshot cannot be written
(read-only directory, blocked path, disk full), the run reports a failure naming
the snapshot path and exits non-zero.

Runtime hosts resolve siblings in the same order: component discovery records
`<name>.ts` over `<name>.js` (warning when both exist), and
`ViewEngine::component_assets` / `ViewEngine::island_assets` return that source
path. A `.ts` path is the script source the build compiles, not compiled
JavaScript; a runtime host must compile it or map it to the compiled asset
before serving it to a browser.

## Importing a component

A page, a layout, a markdown content file or another component imports a
component with a `<link rel="insular-import">` tag on its own line. Four `href`
forms are accepted:

| `href` | Resolved against | Example |
| --- | --- | --- |
| `{{ components('path') }}` (recommended) | the site's `components/` directory, or an alias name | `<link rel="insular-import" href="{{ components('card/card.html') }}">` |
| `{{ content('path.md') }}` | the site's `content/` directory, or an alias name; `.md`/`.mdx` documents only | `<link rel="insular-import" href="{{ content('guide.md') }}" as="guide">` |
| alias name | `aliases` in `insular.json` | `<link rel="insular-import" href="my-card">` |
| relative path (compatibility) | the importing file's directory | `<link rel="insular-import" href="../components/card/card.html">` |

The helper form is resolved at analysis time and does not depend on the
importing file's location; a path that does not exist is an
`unknown component` diagnostic at the import line in `insular check` and the
build. Aliases work with both the bare `href="alias"` form and inside the
helper (`href="{{ components('alias') }}"`).

## Typed prop sidecars (`types.ts`)

An HTML component can opt into typed props with an optional type-only
TypeScript sidecar:

- **Flat component** `components/type-tag.html`: `components/type-tag.types.ts`
  beside it.
- **Directory component** `components/type-tag/type-tag.html` (including
  versioned component roots and their `dist/v<version>/` directories):
  `components/type-tag/types.ts`.

```ts
// components/type-tag.types.ts (flat) or components/type-tag/types.ts (directory)
export type Props = {
  label: string;
  tone?: "neutral" | "accent";
};
```

A sidecar is **type-only**: it may contain type aliases/interfaces, `import type`
statements, and type-only exports, and must export `Props` as an object type
literal (or a simple interface). Value imports and value exports are rejected
with located diagnostics. `component package`, `add`, `update`, and `downgrade`
carry the sidecar as `types.ts` in version manifests; `component clone` copies
or normalizes it to `types.ts`. See
[Component distribution](./distribution.md#optional-prop-sidecar-typests).

An absent sidecar keeps component props permissive, so existing components are
unchanged. When a valid sidecar is present it opts the component into:

- **Template prop checking** in `insular check`, `build`, `dev`, and the LSP:
  missing required props, unknown props (forwarded `class`/`id`/`style`/
  `data-*`/`aria-*` stay allowed), and static literal violations are reported
  with `file:line:col` diagnostics at the invocation. `string`, `number`,
  `boolean`, and string-literal union types are enforced; empty static string
  values are rejected for `string` props, and attributes containing `{{ … }}`
  are treated as dynamic and not value-checked. Complex TypeScript types stay
  declaration-only.
- **TSX interop**: TSX components that import an HTML component with a sidecar
  get typed child-prop checking in the Rust semantic pass (missing, unknown,
  and literal type mismatches) and an editor declaration file generated beside
  the component at `<name>.d.html.ts` (or `<name>.d.svg.ts`) when `insular
  check`/`build` writes authoring types.
- **Fixture validation**: `insular test` validates each fixture's `props`
  against the component sidecar (required, unknown, primitive, and
  string-literal union checks) before rendering and reports every finding in
  one error.
- **Packaged components**: the sidecar is hashed in the version manifest and
  included in the component lock hash; `update`/`downgrade` verify it like any
  other file and refuse local modifications.

Invalid sidecars are reported with their path, line, and column by
`insular check`, `build`, `test`, and `component package`; a build with an
invalid sidecar writes no output.

## Component config

A directory component can include a config file named after the component:

```
components/card/
├── card.html
├── card.css
└── card.config.json
```

`card.config.json`:

```json
{
  "css": {
    "scope": "local"
  }
}
```

| Key | Values | Default | Meaning |
|---|---|---|---|
| `css.scope` | `"local"` or `"global"` | `"global"` | Whether component CSS is scoped to this component. |

`card.config.json` is optional: a missing file keeps the default global scope.
Only `css` and `css.scope` are valid keys. Malformed JSON, an unreadable file,
a non-object root, unknown keys, wrong value types, and unknown scope values
are errors — an invalid config never silently falls back to the global scope.
The analyzer reports every finding in one pass with the config file's
`path:line:column`, so `insular check` and `insular build` fail with a located
diagnostic naming the config file.

## CSS scoping

By default, component CSS is global: selectors in `card.css` apply across the
whole page. This is fine when components are styled through design tokens, but
it can leak styles when components carry their own concrete rules.

Enable local scoping with `css.scope: "local"`:

```json
{ "css": { "scope": "local" } }
```

When enabled:

1. Every root element of the rendered component receives a stable scope class
   and a `data-insular-component` attribute:

   ```html
   <div class="card insular-component-scope-a1b2c3d4" data-insular-component="card">
     …
   </div>
   ```

2. Every selector in `card.css` is prefixed with that scope class:

   ```css
   /* source */
   .card { color: red; }
   .card:hover { color: blue; }

   /* emitted */
   .insular-component-scope-a1b2c3d4 .card { color: red; }
   .insular-component-scope-a1b2c3d4 .card:hover { color: blue; }
   ```

3. Top-level rules inside `@media`, `@supports`, `@container`, and `@layer` are
   also scoped. Rules that are already nested, plus `@keyframes`, `@font-face`,
   `@page`, `@import`, `@charset`, `@namespace`, and `@scope`, are left
   untouched.

The scope class is stable for the same component path on the same machine, so
rebuilds are byte-identical. Because both the HTML and CSS are generated
together, the exact hash does not need to be portable across machines.

## TSX components

A `.tsx` file under `components/` is a component written as a declarative TSX
module. Components import their runtime helpers explicitly from the
`@insular/runtime` module:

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

`state<State>()` declares the initial value and the variants rendered by
`insular test` snapshots. `defineComponent` receives the component name, state,
transition table, and render function. Transition handlers receive
`{ state, props, event, arg }` and return the next state, `{ state, effects }`,
or `{ bridge: … }` to emit a bridge navigation request (see the
[Bridge guide](./bridge.md)).

The Insular-only TSX toolchain is Rust-only: `insular check`, `insular build`,
`insular test`, and the LSP lower, evaluate, and type-check TSX components
inside the CLI/library with the bundled `oxc` crates. No Node.js, Deno, `npm`,
`tsc`, or `node_modules` is required on `PATH` or in a site. The browser runtime
still ships as the embedded JavaScript modules described under
[Islands](./islands.md).

Imports are deliberately Insular-only: components may import the
`@insular/runtime` authoring contract and relative `.ts`, `.tsx`, `.json`,
`.html`, `.svg`, or `.js` files inside the site root. Bare package specifiers
(`lodash`), scoped packages (`@scope/pkg` or anything under `@insular/` other
than `@insular/runtime`), `node_modules` paths, absolute paths, URLs, and
unsupported extensions fail with a located `file:line:col` diagnostic. There is
no bundler-style package resolution by design.

Build-time state extraction and tests evaluate the declarative TSX subset in a
deterministic Rust evaluator: `state<State>()` initial values and variants may
reference top-level `const` values, relative `.json` imports, and literals or
declarative expressions (arithmetic, comparisons, conditionals, template
literals, object/array literals, member access, and effect constructors).
Transition handlers can be evaluated for the documented
`{ state, props, event, arg }` context, returning plain state or the
`{ state, effects? }` / `{ bridge, effects? }` wrapper. The evaluator has no
filesystem, network, clock, or randomness access beyond declared JSON imports
and rejects unsupported syntax or cyclic/deep expressions with a located error.

`insular check` and the LSP also run a Rust semantic type-check pass over the
Insular TSX subset: module boundaries and relative resolution, imported
`@insular/runtime` export names, `Props` type literal members, state
initial/variant values against the declared state type including discriminant
coverage, transition return types, render component tags and child props, and
render template lowering. Unsupported TypeScript type syntax degrades to
unknown rather than producing false diagnostics. Editor completion and `.d.ts`
authoring types remain generated as described under [Authoring types](#authoring-types).

The `render` function is lowered to an Insular template at build time. Props and
state interpolation, conditionals, `.map()` lists, fragments (`<>…</>`),
imported child components, `<slot>`, and `salt` / `bridge` attributes are
supported; arbitrary JavaScript in render position is rejected with a
diagnostic. Email templates and components use the separate static `defineEmail`
contract from `@insular/email` and the email-safe subset documented in the email
guide (`insular docs email`). Fragments render their children as siblings without a wrapper
element on the server and in the browser. When an islanded component's `render`
returns multiple roots (a multi-root fragment or leading text and elements),
the server keeps the roots as siblings and marks their range with
`<!--insular-island-->` / `<!--/insular-island-->` comments around the stamped
roots; the client runtime groups the range as one island, hydrates and patches
the siblings in place, and scopes selectors, listeners and effects to the range.
Single-root island output has no range markers. An island component must render
at least one element root: a template whose roots are only text, comments, or
empty (for example a TSX `render` returning a text-only or empty fragment)
reports a located diagnostic at the `:island` invocation in `insular check` and
`insular build` instead of emitting markers that cannot mount. Marker scanning
is per parent: a stray or unbalanced end marker is ignored, a start marker
replaces any unclosed start in the same parent, and only elements with a
non-empty `data-insular-island` attribute become range roots. The range root
adapter searches every range element for queries and attribute reads, while
`setAttribute` targets the primary range root (the first stamped island element,
or the first element in a hand-built range). Import a `.tsx` child with a normal
default import and use it as a PascalCase JSX component; import an `.html` or
`.svg` child the same way.

An islanded TSX component composes imported children on the client as well as
on the server. The build emits compiled TSX child modules and client component
modules for HTML/SVG children under `tsx/` (import paths are rewritten relative
to each emitted module), so an island under `islands/<name>.js` can load its
children. Import rewriting uses a lexical scanner that skips comments, string
literals, template literals and regex literals, so only real module specifiers
change. Child components render through client component VNodes: props flow
down, a parent state change patches the child view in place, and `key` orders
keyed child lists. VNodes match components by descriptor identity, not by
`name`, so two distinct descriptors that share a name replace each other
instead of patching into the old instance. Forwarded `class`, `id`, `style`,
`data-*`, and `aria-*` attributes merge onto the child roots the same way as
server-side template lowering (`class` and `style` append after the child's own
values), and every child root carries `data-insular-component="<tag>"`.
Forwarding and the outer stamp propagate recursively when a component renders
another component (or a fragment containing one) as its root, matching server
composition. Salt events inside children bubble to the owning island's
transition table, and nested component roots are not mounted as separate
islands. HTML/SVG children are compiled from their template with the client
view codegen subset, so a child using components, slots, or multiple roots
reports a build diagnostic.

State passed to a child component VNode is owned by the child after mount: the
`state` prop seeds the initial state and is stripped from user props, and later
`state` prop changes are ignored while ordinary props still patch the view. A
component without a declared `state` spec (including a compiled HTML/SVG child)
receives `state` as an ordinary template prop on both the server and the
client.

### Binding expressions

Attributes, render-local `const` values, template literals, and text children
accept the same declarative expression subset as HTML templates: paths, string,
number, boolean, and `null` literals, comparisons, `!`, `&&`, `||`, `??`, the
ternary `cond ? a : b`, and array `[a, b]` / object `{ "name": cond }` literals.
Nested members such as `state.meta.open` work inside those expressions.
Integer literals must fit in a signed 64-bit integer and floats must be finite;
overflowing or unparsable numeric literals are rejected with a lex error.

```tsx
const render = ({ props, state }: { props: Props; state: State }) => {
  const closing = state.kind === "closing";
  const classes = ["panel", closing && "panel--closing"];
  return (
    <div
      class={classes}
      hidden={state.kind === "closed"}
      aria-expanded={state.open ? "true" : "false"}
      data-kind={state.kind ?? "idle"}
    >
      <p class={{ "is-open": state.open, "is-closing": closing }}>
        {state.open ? "Open" : "Closed"}
      </p>
    </div>
  );
};
```

- **`class` normalization:** arrays and object maps use Vue `normalizeClass`
  rules on both the server and the client runtime. Non-empty strings are kept,
  falsy entries (`false`, `null`, `0`, `""`, `[]`, `{}`) are dropped, nested
  arrays are flattened, and object maps keep keys whose value is truthy in
  sorted key order. `class` strings keep their existing behavior. Object keys
  are own properties on both sides, including `"__proto__"` in generated views.
- **Boolean attributes:** `hidden={condition}` renders a bare `hidden` when
  true and omits it when false. Boolean attribute interpolation follows HTML
  boolean semantics, so bind `aria-*` values as strings with a ternary (as
  above), not booleans.
- **`style` objects:** `style={{ width: "10px" }}` and any `style` expression
  whose lowered value may be an object or array (ternary branches, `&&`, `||`,
  `??`, nested literals, or a local bound to an object) are rejected at
  lowering with a `file:line:col` diagnostic. Use design tokens, token classes,
  CSS custom properties, or motion components instead; a `style` string or a
  dynamic `style={props.style}` string prop still lowers.
- **Object and array attributes:** non-`class` attributes serialize as compact
  JSON with recursively sorted keys on both the server and the client runtime,
  so source key order never changes the output.
- **Braces in strings:** quoted strings inside expressions may contain `{{` or
  `}}`; the interpolation scanner ignores braces inside string literals.
- **False children:** `false` child values, including `{cond && false}`, render
  nothing on both the server and the client runtime, while `null` is omitted.
  `{cond && "text"}` renders nothing when the condition is falsy; conditions
  still follow the truthiness caveat below.
- **Truthiness caveat:** the server evaluator treats empty lists and maps as
  falsy, while TSX render functions execute as native JavaScript on the client
  where empty arrays and objects are truthy. Keep `&&`, `||`, and `?:` conditions
  on booleans, strings, numbers, or `null` (for example `state.items.length > 0`
  instead of `state.items`). Class map normalization uses Insular truthiness on
  both sides, but avoid relying on collection truthiness inside native JS
  operators.

Add `island="name"` to a component invocation when a TSX component needs its
transitions in the browser:

```tsx
<Counter label="Clicks" island="counter" />
```

The build emits an island module for the component, hydrates the component root
in place, and delegates `click`, `input`, `change`, `keydown`, and `submit` salt
bindings to its transitions. Components that also declare lifecycle hooks or
additional delegated events (below) get those wired into the generated island
module; components that declare neither keep the same generated output.

An islanded component can receive explicit server state from the page (for
example `state="{{ state }}"`). The server renders with the explicit `state`
prop when present and otherwise with `state.initial`, and serializes the
effective state under the reserved `state` entry in `data-insular-props`. The
client seeds the island model from that entry and falls back to `state.initial`
when it is absent, so hydration uses the same state that produced the server
markup. `state` is reserved for components that declare a TSX state spec:
stateful components receive the other prop entries as user props, and later
`state` prop changes do not replace the mounted instance state. Stateless
components, including compiled HTML/SVG children, keep `state` as a normal
template prop matching the server renderer.

Host-mounted TSX roots are discovered by `autoMountTsxIslands` through
`data-insular-component="<name>"` (where `<name>` selects the component
descriptor), and wrapper-free range islands are grouped by their runtime
markers. Props are read from `data-insular-props`, falling back to `data-props`
only when `data-insular-props` is absent or empty (an empty
`data-insular-props` does not shadow a populated `data-props`). Malformed props
are logged as `insular: invalid props for island "<name>": …` and that root is
skipped, matching HTML island mounting. The client runtime requires native ES
modules and ES2022 `Object.hasOwn`; see the browser baseline in the islands
guide.

### Transition effects

A transition normally returns the next state. To ask the runtime to do
something imperative, return `{ state, effects }` (or `{ bridge, effects }` to
emit a bridge event as well). A plain state stays supported; a wrapper is
recognized by its own `state` or `bridge` key, so those two keys stay reserved
on plain state objects.

```tsx
import {
  after,
  defineComponent,
  emitEvent,
  focusOn,
  request,
  state,
} from "@insular/runtime";

const transitions = {
  open: () => ({
    state: { phase: "open" },
    effects: [focusOn("#catalog-name", { select: true })],
  }),
  close: ({ state }) =>
    state.phase === "open"
      ? { state: { phase: "closing" }, effects: [after(140, "closed")] }
      : state,
  closed: ({ state }) =>
    state.phase === "closing" ? { phase: "closed" } : state,
  save: () => ({
    state: { phase: "busy" },
    effects: [
      request({
        url: "/save",
        method: "POST",
        form: "#edit-form",
        target: "#panel",
        swap: "innerHTML",
        history: "push",
        onDone: "saved",
        onError: "failed",
      }),
    ],
  }),
};
```

The `Effect` union and constructors exported from `@insular/runtime` (and
declared in the generated `.insular/runtime.d.ts`):

| Constructor | Effect | Runtime behaviour |
|---|---|---|
| `focusOn(selector, { select? })` | `focus` | Focus the matching element inside the island root; `select: true` selects its text (`select()` or `setSelectionRange`). |
| `scrollIntoView(selector, { block? })` | `scrollIntoView` | Scroll the matching element into view (`block: "center"` by default); uses `behavior: "auto"` under reduced motion. |
| `after(ms, action, arg?)` | `after` | Schedule a follow-up action message into the reducer after `ms`. The timer is cleared on unmount or a superseding transition and preserved across no-op messages; under reduced motion it runs as a zero-delay timer. |
| `animationEnd(selector, action)` | `animationend` | Listen once for `animationend` on the matching element and dispatch the follow-up action. The listener is removed on unmount or a superseding transition and preserved across no-op messages; under reduced motion the follow-up runs as a zero-delay timer. |
| `request(options)` / `submitForm(options)` | `request` | Submit through the bridge (`bridge.ts`): encodes fields from the `form` selector (named, non-disabled inputs/selects/textareas), adds the CSRF token, sends `X-Insular-Bridge`, optionally `GET` as a query string, swaps the response into `target` (`swap` defaults to `innerHTML`), updates history (`push`/`replace`/`none`) on success, and dispatches `onDone` or `onError` as reducer actions. Repeated field names and multi-select options are encoded as repeated keys in document order. See the [Bridge guide](./bridge.md). |
| `historyPush(url)` / `historyReplace(url)` | `history` | Push or replace the browser URL. Missing window/history is a no-op; a `SecurityError` from a cross-origin URL is reported to `console.error` without aborting later effects. |
| `storageSet(area, key, value)` / `storageRemove(area, key)` | `storage` | Set or remove a `session` or `local` storage entry; storage errors are reported and never crash the island. |
| `emitEvent(name, detail?)` | `emit` | Dispatch a custom DOM event from the island root with `detail`. |
| `broadcast(name, detail?)` | `broadcast` | Publish `detail` to subscribers of the named cross-island channel. |

Effects run **after render**, in declaration order: a `focusOn` selector can
match markup that only exists in the next state, and an `emitEvent` listener
observes the patched DOM. Both mount paths use the same executor: generated
`out/islands/<name>.js` modules mounted by `createIsland`/`mountAll`, and
host-rendered components mounted by `mountTsxComponent`/`autoMountTsxIslands`.

**Stale follow-up guard.** Follow-up actions from timers, animations and
requests re-enter the same reducer; they are ordinary messages. Guard the
phase inside the transition instead of tracking timers: `closed` only acts when
`state.phase === "closing"` and returns the state unchanged otherwise, so a
late request response or reused transition cannot close a panel the user
reopened. The runtime clears pending `after` timers and `animationend`
listeners on a superseding transition and on unmount, while request follow-ups
are filtered by this phase guard. A no-op message that returns the same state
with no effects leaves pending timers and listeners in place, so unrelated
listener or interval traffic does not cancel a running transition cleanup.

**Reduced motion at the effect edge.** Effects check
`(prefers-reduced-motion: reduce)` when they run, never inside `render`: under
reduced motion `after` and `animationend` schedule their follow-up action as a
zero-delay timer (instead of dispatching synchronously, so a self-rescheduling
transition cannot overflow the stack), and `scrollIntoView` scrolls with
`behavior: "auto"` instead of `"smooth"`. The scheduled timer follows the same
cleanup rules as a normal timer: it is cancelled on unmount or a superseding
transition.

### Lifecycle hooks

Add a `lifecycle` object to `defineComponent` to run work around the island's
DOM lifecycle. Hooks receive `{ props, state, root, dispatch }`; `updated` also
receives `previousState`. `dispatch(action, arg?)` sends an ordinary transition
action back into the reducer (its transition receives a synthetic
`insular:dispatch` event).

```tsx
export const Rows = defineComponent<Props, State>({
  name: "rows",
  state: rowsState,
  transitions,
  render,
  lifecycle: {
    mount: ({ root }) => {
      root.setAttribute("data-ready", "true");
      return () => root.removeAttribute("data-ready");
    },
    updated: ({ root, state, previousState }) => {
      if (state.items.length !== previousState.items.length) {
        root.setAttribute("data-count", String(state.items.length));
      }
    },
    unmount: ({ root }) => {
      root.removeAttribute("data-count");
    },
  },
});
```

- Hooks run **after render** and are browser-only, so server rendering and
  hydration stay deterministic; the server template and markup are unchanged.
  `mount` runs once after the initial render (after hydration), `updated` runs
  after each state transition that re-renders (not for bridge-only outcomes),
  and `unmount` runs before the island is torn down while the DOM is still
  present.
- `mount` and `updated` may return a cleanup function. An `updated` cleanup
  runs before the next `updated` and again on unmount, after the `unmount` hook;
  the `mount` cleanup runs last. Updated cleanups are kept as a stack, so a
  transition dispatched synchronously from inside an `updated` hook does not
  clobber the nested hook's cleanup; every queued cleanup runs on the next
  update or unmount. The runtime clears stored hooks on destroy.
- The generated island module wires only the hooks you declare (`mounted`,
  `updated`, `unmounted` on the runtime module contract). `mountTsxComponent`
  runs the same hooks for host-mounted components.

### Delegated events

Use the `events` map on `defineComponent` to listen for names beyond the
built-in salt set (drag, focus/scroll, or custom DOM events). Each entry is an
action name or `{ action, selector? }`; the listener is attached once to the
island root in the capture phase, so non-bubbling events such as `scroll` work
and the selector matches the closest ancestor of the event target.

```tsx
export const Rows = defineComponent<Props, State>({
  name: "rows",
  state: rowsState,
  transitions: {
    dragStart: ({ event }) => {
      /* read event.target */
      return state;
    },
    drop: ({ state, event }) => {
      event.preventDefault();
      /* compute the reordered state */
      return state;
    },
    selectionChanged: ({ state, arg }) => {
      /* arg is the CustomEvent detail */
      return state;
    },
  },
  events: {
    dragstart: { selector: ".row", action: "dragStart" },
    dragover: { selector: ".row", action: "dragOver" },
    drop: { selector: ".row", action: "drop" },
    "selection:change": { selector: ".row", action: "selectionChanged" },
    scroll: { selector: ".list", action: "scrolled" },
    ping: "ping",
  },
  render,
});
```

Events route through the same transition table, state update and effects
execution as salt bindings. Native events arrive as `event`; a custom event's
`detail` is passed as `arg` when present (including `null`, omitted when
`undefined`). Only `CustomEvent`s supply `detail`: native events never populate
`arg`, even though UIEvent-derived events carry a default `detail` of `0`. An
empty entry or a malformed declaration is ignored at runtime, and invalid
static declarations are reported by `insular check`/`build` as manifest errors.
Only declared event names add listeners; undeclared events never reach a
transition.

The built-in salt event names (`click`, `input`, `change`, `keydown`, `submit`)
are reserved: declaring one in `events` is rejected by `insular check`/`build`
with a located manifest diagnostic, and the runtime ignores it so a salt
binding cannot double-dispatch the same transition. Use a salt binding for
those events or a custom event name such as `selection:change`.

### Cross-island channels

Islands coordinate through named channels in the runtime module instead of
document-level globals or `document` listeners:

```tsx
import { broadcast, defineComponent, subscribe } from "@insular/runtime";

const lifecycle = {
  mount: ({ dispatch, root }: { root: Element; dispatch: (action: string, arg?: unknown) => void }) => {
    const off = subscribe<{ id: string }>("selection", (detail) => {
      dispatch("selected", detail);
    });
    return off;
  },
};

// On the publishing island, return a broadcast effect from a transition:
effects: [broadcast("selection", { id: state.selected })];
```

- `subscribe(channel, listener)` returns an idempotent cleanup; call it from a
  lifecycle cleanup so the island detaches on unmount.
- `publish(channel, detail?)` delivers synchronously to current subscribers in
  subscription order; a listener removed during delivery still finishes the
  current snapshot. Listener errors are logged and never stop other listeners.
- `broadcast(name, detail?)` is a transition effect (`t: "broadcast"`) that
  publishes through the same registry after render, alongside `emitEvent`
  (which dispatches a custom DOM event from the island root).

### Declarative motion

Insular ships one generic built-in motion component with an `as` target for
both HTML templates and TSX components, including lowercase SVG targets and
declarative path animations (stroke draw and motion along a path). It requires
no npm package or `node_modules` import.

**HTML templates.** Import the built-in namespace explicitly, then use
`<motion>` like any component:

```html
<link rel="insular-import" href="insular:motion">
<motion
  as="article"
  class="card"
  initial="{{ { opacity: 0, y: 12 } }}"
  animate="{{ { opacity: 1, y: 0 } }}"
  exit="{{ { opacity: 0 } }}"
  while-hover="{{ { scale: 1.04 } }}"
  while-tap="{{ { scale: 0.96 } }}"
  while-focus="{{ { rotate: 2 } }}"
  transition="{{ { duration: 0.25, easing: 'ease-out', delay: 0.05 } }}"
>
  <h2>{{ title }}</h2>
  <p>{{ body }}</p>
</motion>
```

**TSX components.** Import `Motion` from `@insular/runtime`. The server
template lowering maps it to the same built-in component, the client lowering
emits `h(Motion, …)`, and the generated `.insular/runtime.d.ts` declares
`Motion`, `MotionProps`, `MotionValues`, `MotionVariants`, `MotionTransition`,
`MotionPathDraw`, and `MotionPathFollow`:

```tsx
import { defineComponent, Motion, state } from "@insular/runtime";

const render = ({ props, state }: { props: Props; state: State }) => (
  <section>
    {state.open ? (
      <Motion
        as="div"
        initial={{ opacity: 0, y: 12 }}
        animate={{ opacity: 1, y: 0 }}
        exit={{ opacity: 0 }}
        whileHover={{ scale: 1.04 }}
        whileTap={{ scale: 0.96 }}
        transition={{ type: "spring", stiffness: 140, damping: 18 }}
      >
        <p>{props.label}</p>
      </Motion>
    ) : null}
  </section>
);
```

**SVG and path animations.** Point `as` at a lowercase SVG element and forward
SVG geometry/presentation attributes directly. `path-draw` draws or erases a
stroke without measuring the path; `path-follow` moves the element along an SVG
path with CSS motion paths:

```html
<link rel="insular-import" href="insular:motion">
<motion as="svg" viewBox="0 0 120 40" width="120" height="40" role="img" aria-label="Progress">
  <title>Progress</title>
  <motion
    as="path"
    d="M4 20 H116"
    fill="none"
    stroke="currentColor"
    stroke-width="2"
    path-draw="{{ { from: 0, to: 1 } }}"
    transition="{{ { duration: 0.2, easing: 'ease-out' } }}"
  ></motion>
  <motion
    as="circle"
    cx="4"
    cy="20"
    r="4"
    path-follow="{{ { path: 'M0 0 L112 0', from: 0, to: 1 } }}"
    transition="{{ { duration: 0.2, easing: 'ease-out' } }}"
  ></motion>
</motion>
```

```tsx
<Motion
  as="path"
  d="M4 20 H116"
  fill="none"
  stroke="currentColor"
  pathDraw={{ from: 0, to: 1 }}
  transition={{ duration: 0.2, easing: "ease-out" }}
/>
```

The HTML and TSX surfaces are equivalent: both resolve the same prop aliases
(`whileHover` / `while-hover`, `pathDraw` / `path-draw`), the same
deterministically sorted config JSON in `data-insular-motion`, the same
deterministic declaration block and path attributes, and the same style
delivery mode.

#### Motion style delivery modes

`insular.json` selects how initial motion declarations are delivered:

```json
{
  "motion": { "styles": "stylesheet" }
}
```

- **`"stylesheet"` (default).** No motion `style=` attribute is emitted.
  Instead the element carries `data-insular-motion-style="<id>"`, where `<id>`
  is the lowercase 16-hex-digit FNV-1a 64 hash of its declaration block
  (`opacity`/`transform` plus path custom properties). Caller `style="…"` is
  left untouched. The static build scans each rendered page, sorts and
  deduplicates rules by id, and emits `[data-insular-motion-style="<id>"]{…}`
  in a per-page content-hashed `motion-<hash>.css` linked first in `<head>`
  before component, theme, and authored stylesheets; pages with no motion
  declarations emit no CSS asset. Identical rule sets share one asset, and
  identical elements/pages share rules. Because the generated selector has the
  same single-class specificity as a component class and comes earlier in the
  cascade, author CSS can override initial motion values before JavaScript runs.
  `ViewEngine` page/content/file rendering emits the same rules as a
  per-response `<style data-insular-motion-rules>` block because a dynamic host
  cannot precompute a static per-page asset.
- **`"inline"` (explicit opt-in).** Initial declarations are merged into the
  element's `style` attribute before the caller style, matching the historical
  output. This is the documented CSS-05 exception: no `motion-<hash>.css` asset
  or `data-insular-motion-style` attribute is emitted. Use it when a host needs
  self-contained fragments or when author CSS cannot be ordered after the
  generated stylesheet.

The client `motionVNode` builder computes the identical style id from the same
declaration string and emits the matching `data-insular-motion-style` (or
`style` in inline mode) attribute, so hydration attribute diffs stay clean.
Generated HTML island views pass `"inline"` in inline mode, and TSX client
modules/islands call `setMotionStyleMode("inline")`. In both modes the runtime
applies the initial declarations inline on mount (including the path
`--insular-motion-dash-to`/`--insular-motion-path-to` custom properties and
`offset-path`/`offset-distance`), so fragments swapped through bridges or SSR
hosts without a matching stylesheet rule start correctly without a flash; while
animating, inline values from the runtime override the generated rule.

#### Motion props

| Prop | Value | Meaning |
|---|---|---|
| `as` | lowercase tag name (default `div`) | Target HTML or lowercase SVG element (`svg`, `g`, `path`, `circle`, `ellipse`, `line`, `polyline`, `polygon`, `rect`, `text`, …). Invalid or document-level/script tags fall back to `div`. Void HTML tags (`img`, `input`, …) ignore children. |
| `initial` | values map, variant name, or `false` | Starting values for the enter animation; delivered as a deterministic generated stylesheet rule (`data-insular-motion-style`) by default, or as an inline `style` in inline mode. |
| `animate` | values map, variant name, or array of variant names | Target values after mount. |
| `exit` | values map or variant name | Target values before an island patch removes the element. |
| `variants` | map of variant name to values map | Named targets usable by `initial`, `animate`, `exit`, and gesture props. |
| `transition` | transition object | `type: "tween" \| "spring"`, `duration` (seconds, default `0.3`), `easing` (named CSS easing or `[x1, y1, x2, y2]`), `delay` (seconds), `stagger` (seconds per motion sibling index), spring `stiffness` (default `100`), `damping` (default `10`), `mass` (default `1`). Spring is selected by `type: "spring"` or the presence of `stiffness`/`damping`/`mass`. |
| `whileHover` | values map or variant name | Gesture target while the pointer is over the element (`pointerenter`/`pointerleave`). |
| `whileTap` | values map or variant name | Gesture target while pressed (`pointerdown`/`pointerup`/`pointercancel`). |
| `whileFocus` | values map or variant name | Gesture target while focused (`focus`/`blur`). |
| `pathDraw` | `{ from?, to? }` or variant name | SVG stroke draw preset. `from`/`to` are progress numbers in `[0, 1]` (default `0` → `1`; `{ from: 1, to: 0 }` draws off). Requires a static SVG shape `as` target (`path`, `circle`, `ellipse`, `line`, `polyline`, `polygon`, `rect`). |
| `pathFollow` | `{ path, from?, to? }` or variant name | Motion along an SVG path using `offset-path: path('…')` and `offset-distance`; `path` must be safe SVG path data starting with `M`/`m`, and `from`/`to` are progress numbers in `[0, 1]` (default `0` → `1`). Works on HTML and SVG targets. |

Motion values are numeric `opacity` and the compositor-friendly transform
fields `x` (translateX px), `y` (translateY px), `scale`, `scaleX`, `scaleY`,
and `rotate` (degrees). `style` remains a string; arbitrary `style` objects are
still rejected in TSX. Forwarded `class`, `id`, `style`, `data-*`, and `aria-*`
attributes apply to the target element; in inline mode component style (initial
motion values) merges before the caller's style string, while stylesheet mode
leaves the caller's `style` untouched. When `as` statically targets an SVG
element, the fixed SVG allowlist is also forwarded: geometry (`d`, `cx`, `cy`,
`r`, `rx`, `ry`, `x`, `y`, `x1`, `y1`, `x2`, `y2`, `width`, `height`, `points`,
`viewBox`, `pathLength`, `preserveAspectRatio`, `xmlns`), presentation (`fill`,
`fill-opacity`, `fill-rule`, `stroke`, `stroke-width`, `stroke-linecap`,
`stroke-linejoin`, `stroke-miterlimit`, `stroke-dasharray`, `stroke-dashoffset`,
`stroke-opacity`, `vector-effect`, `clip-path`, `clip-rule`, `mask`, `filter`,
`marker-start`, `marker-mid`, `marker-end`), and accessibility (`role`,
`focusable`, `tabindex`). Using an SVG attribute on a non-SVG target, or with a
dynamic `as` expression, reports a located diagnostic; other attributes (for
example `href` or `title`) are rejected with a located diagnostic instead of
being silently dropped, and `key` remains client VNode metadata rather than a
DOM attribute. CamelCase SVG elements (`clipPath`, `linearGradient`) are
authored as literal children of `as="svg"`; motion `as` targets stay lowercase.
`pathDraw` and `pathFollow` ignore non-numeric/out-of-range values and invalid
path data deterministically at runtime; static `pathFollow` path strings and
`pathDraw` ranges are validated during analysis with `file:line:col`
diagnostics. Announced SVGs should use `role="img"` with `aria-label` or a
`<title>` child; decorative SVGs should use `aria-hidden="true"`. The import
supports `as="name"` aliases with the same tag-name validation as file imports
(empty, whitespace/separator, `insular-`-prefixed, reserved, and standard HTML
names report an `invalid import name` diagnostic). Analysis errors in lowered
TSX motion templates propagate from `insular check` and `insular build` with
`file:line:col` locations.

#### Runtime, SSR, and tree-shaking

- **Deterministic SSR.** The server emits the target element with
  `data-insular-motion` (canonical sorted JSON config) and, in the default
  stylesheet mode, `data-insular-motion-style="<id>"` with no motion `style=`,
  e.g.
  `<div data-insular-motion="{&quot;animate&quot;:{&quot;opacity&quot;:1,&quot;y&quot;:0},&quot;initial&quot;:{&quot;opacity&quot;:0,&quot;y&quot;:12}}" data-insular-motion-style="c3952f86f8247468">…</div>`.
  Inline mode emits the same config with the declarations merged into
  `style="opacity:0;transform:translateY(12px)"`. Path presets add
  deterministic declarations after the initial `opacity`/`transform` style:
  `--insular-motion-dash-to` for `pathDraw`, and `offset-path:path('…')`,
  initial `offset-distance` and `--insular-motion-path-to` for `pathFollow`.
  `pathDraw` also emits `data-insular-motion-draw`, `pathLength="1"`,
  `stroke-dasharray="1"` and the initial `stroke-dashoffset` (`1 - from`);
  `pathFollow` emits `data-insular-motion-follow`. The client VNode builder
  produces byte-identical attributes and declarations for the same motion
  props, mode, and forwarded set, so hydration is clean and there is no layout
  shift. The client patcher creates SVG elements in the SVG namespace. No npm
  package or `node_modules` dependency is required.
- **Progressive enhancement.** Pages with motion get a small safety `<style>`
  and `<noscript><style>` block: it overrides the initial hide (inline style or
  generated stylesheet rule) with `opacity: 1; transform: none` using
  `!important` when scripting is unavailable or `prefers-reduced-motion:
  reduce` matches before the runtime marks the element ready, and jumps
  `stroke-dashoffset`/`offset-distance` to the final
  `--insular-motion-dash-to`/`--insular-motion-path-to` values for path
  presets. Under reduced motion the runtime applies the final target state
  immediately and does not animate gestures, path presets or exits.
- **Enter and exit.** Mounting resolves `initial` → `animate` with the tween or
  spring driver. Native Web Animations API (`element.animate`) runs tween
  transitions when available, with a small JavaScript interpolation fallback;
  springs use a small physics integration loop. Gesture state composes over the
  base target and interrupts an in-flight animation. Exit animations defer DOM
  removal in the island patcher: the element is marked
  `data-insular-motion-exiting`, ignored by the next patch, animated to `exit`,
  and removed when the animation finishes. Exit requires a rendered `exit`
  config so the `presence` feature is included in the page bundle.
- **Path presets.** `pathDraw` and `pathFollow` run in the optional `path`
  feature module with the same transition object (`duration`, `easing`,
  `delay`, `stagger`, tween or spring) and share the mount lifecycle: the
  element is marked ready after both enter and path work finish, gestures
  still compose over the base target, `insular:render` swaps mount new path
  elements, and unmount cancels in-flight path work. The runtime never measures
  paths or parses path geometry; stroke drawing uses `pathLength="1"`
  normalization and path following uses CSS motion paths.
- **Salt, bridge, and `insular:render` swaps.** The motion bundle listens for
  `insular:render` and mounts newly inserted `[data-insular-motion]` elements
  after salt/bridge swaps or island re-renders, just like salt. Already-mounted
  elements are skipped. On mount the runtime applies the element's initial
  declarations inline from its config (including path custom properties), so a
  swapped fragment without a matching generated stylesheet rule starts at its
  initial state without a flash; animation values then stay inline and override
  the generated rule.
- **Per-feature bundles.** Like salt, the build scans each rendered page for
  `data-insular-motion` configs and emits one content-hashed
  `motion-<hash>.js` per identical feature set. The base bundle includes the
  tween driver; optional modules are `spring`, `gesture` (`whileHover`,
  `whileTap`, `whileFocus`), `presence` (`exit`), and `path` (`pathDraw`,
  `pathFollow`). Pages with identical
  features share a bundle; pages without motion emit no motion script, no
  motion style block, and no motion bundle. In stylesheet mode the build also
  emits one content-hashed `motion-<hash>.css` per unique set of declaration
  rules (sorted by id) and links it first in `<head>`; pages with no motion
  declarations emit no CSS asset. The motion bundle is standalone and does not
  import the island runtime. Pages with HTML islands compile motion
  invocations in `view.js` to `motionVNode(...)` (with `"inline"` in inline
  mode).
- **Minification and per-page loading.** The build generates `dist/*.js` from
  the TypeScript sources with `oxc` at Rust build time (no Node build path):
  sources are transpiled, compressed, identifier-mangled where safe, and
  emitted minified and deterministic. Generated island views, TSX modules and
  island scripts have their `@insular/runtime` named imports rewritten to
  direct runtime module files (`./vdom.js`, `./expr.js`, `./component.js`, …),
  and the page bootstrap imports `mountAll` from `/islands/island.js`. A page
  therefore fetches only the dependency closure of the modules its islands
  use: a plain HTML island loads 7 modules (29,231 B raw / 11,711 B gzip), a TSX
  island with lifecycle/events/effects loads 10 modules (38,466 B raw /
  15,392 B gzip), while the full barrel (12 modules, 39,735 B raw / 15,981 B
  gzip) remains emitted as `islands/runtime.js` and mapped to
  `@insular/runtime` as the fallback for user imports, host-rendered pages,
  gallery previews, and namespace/default imports that cannot be rewritten.
  `scripts/usage-report.mjs` prints the per-module, per-usage, and
  motion-feature footprint report and enforces the per-usage caps. The HTML
  island profile counts the bootstrap plus every direct runtime module imported
  by a generated HTML island view, read from a fixture that the Rust test suite
  keeps equal to the actual generated view; an unknown imported runtime module
  fails the report instead of being silently ignored.
- **Budgets.** The island runtime stays within its 40 KiB raw / 16 KiB gzip
  budget (observed 39,735 B raw / 15,981 B gzip) and the per-usage budgets of
  30 KiB / 12 KiB for HTML islands (29,231 B / 11,711 B) and 39 KiB / 16 KiB
  for TSX islands (38,466 B / 15,392 B). Motion feature modules have a
  worst-case budget of 16 KiB raw / 7 KiB gzip in
  `crates/insular/js/runtime/scripts/check-size.sh` (observed 16,112 B raw /
  6,646 B gzip; a tween-only bundle is 9,245 B raw / 3,764 B gzip and a
  tween+path bundle is 13,578 B raw / 5,390 B gzip). Generated per-page motion
  CSS assets have a 2 KiB raw budget (`MOTION_CSS_ASSET_BUDGET`); a
  representative three-rule asset measures 288 B and a single motion-card rule
  84 B.
- **Deferred motion slices.** Drag and momentum (`drag`, `whileDrag`),
  scroll-linked progress (`scroll`), layout/shared-layout FLIP (`layout`), and
  SVG path morphing (`pathMorph`) are explicitly deferred follow-up slices in
  `PLAN.md` §18; passing them now reports a located "deferred motion slice"
  diagnostic instead of silently ignoring the prop. Scroll-linked and FLIP
  work can build on the existing keyed patch and gesture infrastructure, and
  path morphing needs a normalized path parser/interpolator shared by SSR
  validation and the client runtime, without changing the component surface
  above.
- **Manifest and snapshots.** Compiled TSX component manifests include the
  detected motion features under `usage.motion`; component HTML snapshots and
  the gallery fixture include the deterministic motion markup and stylesheet
  style id (or inline style in inline mode).
  Browser API support: WAAPI tweening when `element.animate` exists (modern
  Chromium, WebKit, Firefox), with the JavaScript fallback for other
  environments; transforms and opacity only, so animations stay on the
  compositor where the browser can promote them. SVG path presets rely on
  `pathLength` stroke normalization and CSS `offset-path: path(…)`/
  `offset-distance` support (modern Chromium, WebKit and Firefox); older
  browsers keep the deterministic initial SVG markup. Accessibility: motion is
  non-essential enhancement, respects reduced motion, and never replaces
  content or focus semantics; announced SVGs use `role="img"` with a label or
  `<title>`, decorative ones use `aria-hidden="true"`.

### Authoring types

`insular check` and non-dry-run `insular build` write `.insular/runtime.d.ts` and
`.insular/components.d.ts` next to the site config and create a `tsconfig.json`
with the `@insular/runtime` path mapping when the site has none (an existing
`tsconfig.json` is left untouched). Text editors use that config to resolve the
helpers, page and layout descriptors (`definePage`, `defineLayout`,
`PageDescriptor`, `LayoutDescriptor`, `PageContext`, `LayoutContext`),
lifecycle hooks (`LifecycleHooks`, `LifecycleContext`), event declarations
(`ComponentEvents`, `ComponentEventSpec`), channels (`subscribe`, `publish`,
`broadcast`), effects, JSX elements, fragments (`h.fragment`), and `.html`
component imports; the generated `tsconfig.json` includes
`components/**/*.tsx`, `pages/**/*.tsx`, and `layouts/**/*.tsx`. The project's
own Rust semantic pass (used by `insular check` and the LSP) enforces the same
Insular contract without needing `tsc` or `npm`, as described under TSX
components above. The browser resolves the same specifier through the page
import map.

### Distributing TSX components

`insular component package` copies `<name>.tsx` into `dist/v<version>/` with
hashes (alongside `.html`/`.css` when present), `insular component add`
installs it from a URL, local path, or git repository, and `insular component
clone` writes the editable `<name>.tsx` fork (renaming it with `--as`). Versioned
TSX components are rendered through their precompiled templates and support the
default manifest version and `:version`. See
[Component distribution](./distribution.md) for the full workflow.

### TSX pages and layouts

Pages under `pages/` and layouts under `layouts/` can be authored in `.tsx` in
addition to `.html` (and `.md`/`.mdx` content pages). They use the same
`@insular/runtime` contract and Rust-only toolchain as TSX components:

```tsx
// pages/about.tsx
import { definePage } from "@insular/runtime";
import Counter from "../components/counter.tsx";

export type Props = { title: string };

const render = ({ props }: { props: Props }) => (
  <>
    <template slot="header"><strong>{props.title}</strong></template>
    <h1>{props.title}</h1>
    <Counter label="Clicks" island="counter" />
  </>
);

export const Page = definePage<Props>({
  defaults: { title: "About" },
  render,
});
```

```tsx
// layouts/base.tsx
import { defineLayout } from "@insular/runtime";

const render = () => (
  <html>
    <body>
      <header><slot name="header">Fallback</slot></header>
      <main><slot></slot></main>
    </body>
  </html>
);

export const Base = defineLayout({ render });
```

- `definePage<Props>({ render, defaults?, document? })` lowers `render` to a
  page template. `defaults` is a deterministic static object evaluated at build
  time and merged below `site`, `data/*`, sidecars, and injected `page`.
  Sidecars (`pages/<stem>.json`) and dynamic `[param].tsx` route sidecars follow
  the HTML page rules; `page.path` keeps the `.tsx` path while URLs and output
  paths follow the `.html` rules.
- `defineLayout<Props>({ render, document? })` lowers to a layout template.
  Layouts use `<slot>` and `<slot name="name">` with fallback children; pages
  fill named slots with top-level `<template slot="name">` elements. Layouts
  may be full documents, and `document: true` prepends `<!doctype html>`.
- Pages are fragments by default. Setting `document: true` marks a full
  document (prepending `<!doctype html>`) and rejects configured or sidecar
  layouts. A fragment whose lowered render has an `<html>` root reports a
  located diagnostic asking for `document: true`.
- Imported components, islands (`island="name"` on a TSX component), salt and
  bridge bindings, and `<Motion>` work as in HTML pages. Pages and layouts are
  stateless: `state`, `transitions`, `lifecycle`, and `events` are rejected
  with located diagnostics; put interactive behavior in an island component.
- `.html` takes precedence over `.tsx` for the same page or layout stem (with a
  stderr warning). Distinct sources mapping to the same output (for example a
  TSX page and a markdown content page) fail with an output-collision
  diagnostic. TSX pages and layouts are never emitted as `out/tsx/` component
  artifacts.
- `insular check`, `insular build`, `ViewEngine`, the LSP, and generated
  authoring types (`definePage`, `defineLayout`, descriptor/context types, and
  `tsconfig.json` includes for `pages/**/*.tsx` and `layouts/**/*.tsx`) support
  these files. See the build pipeline guide for the lowering and check order.

## When to scope

- Use **global** scope when components are purely token-driven (recommended for
  most design-system work).
- Use **local** scope when a component needs concrete selectors that should not
  affect sibling components, or when you are vendoring third-party components
  whose styles you want to isolate.

Local scoping is opt-in so token-driven components keep the smallest possible
output and the simplest debugging experience.
