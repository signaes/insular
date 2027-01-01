# Bridge requests, fragments, and streams

The bridge is Insular's partial-navigation layer: a link, form, salt action, or
TSX transition can request HTML from the server and swap it into the current
page without a full reload. The client runtime lives in the Salt bundle and in
the TSX island runtime's `bridge.ts` module; the server only needs to return
the requested HTML fragment.

## Request and response contract

- Every bridge request sends `X-Insular-Bridge: 1`, merged with any custom
  headers supplied by `request(...)`. Backends can use this header to return a
  fragment instead of a full page.
- Component-fragment requests (`get.component`, `post.component`,
  `put.component`, and `ViewEngine` fragment endpoints) also send
  `X-Insular-Component: true`.
- A non-2xx HTTP response or network/fetch error is treated as a failure: the
  target is left unchanged and an `insular:bridge-error` event (bubbling,
  `detail: { url, error }`) is dispatched on the target.
- On success the response text is swapped into every resolved target and each
  target dispatches a bubbling `insular:render` event. The Salt runtime, island
  runtime, and motion runtime listen for `insular:render` to mount new salt
  bindings, islands, and `[data-insular-motion]` elements.
- While a request is in flight, Salt marks each target with the
  `data-insular-bridge-requesting` attribute and removes it when the request
  finishes. With Salt, swaps run inside `document.startViewTransition()` when
  the browser supports it.

### Targets and swap modes

`target` resolves as follows:

| Target value | Resolves to |
|---|---|
| omitted / `"self"` | The event's current target element (for Salt actions) |
| `"document"` | `document.body` |
| CSS selector or array of selectors | All matching elements (deduplicated) |
| Salt `scope(...)` target | The scoped element(s) relative to the trigger |

| `swap` | Effect |
|---|---|
| `innerHTML` (default) | Replace the target's children with the response HTML. |
| `outerHTML` | Replace the target element itself. |
| `append` | Insert the response HTML at the end of the target. |
| `prepend` | Insert the response HTML at the start of the target. |
| `none` | Do not modify the DOM (still runs the request and `insular:render`). |

## `:bridge` links and forms

`:bridge` on an `<a href>` or `<form action>` intercepts normal navigation
and performs a bridge request instead. Its value is an optional JSON config
object:

```html
<a href="?product=desk"
   :bridge='{"target":"#panel","swap":"innerHTML","history":"push"}'>
  Desk
</a>

<form action="/search" method="get"
      :bridge='{"target":"#results","history":"replace"}'>
  <input name="q" />
</form>
```

| Field | Values | Default |
|---|---|---|
| `target` | Selector, selector list, `self`, or `document` | `document` |
| `swap` | `innerHTML`, `outerHTML`, `append`, `prepend`, `none` | `innerHTML` |
| `history` | `push`, `replace`, `none` | `push` for links, `none` for forms |

- Clicks with modifier keys, non-primary buttons, or `defaultPrevented` events are
  ignored, and cross-origin links are not intercepted.
- GET forms encode their `FormData` into the query string; other form methods
  send the `FormData` as the request body.
- `history` updates the browser URL only after a successful swap; a failed
  request leaves the URL untouched. Invalid config logs a console error and
  falls back to the defaults.
- On `popstate` (back/forward), the bridge re-requests the URL in the address
  bar with `X-Insular-Bridge: 1` and swaps into the target/swap recorded in
  `history.state` for that entry (or the defaults), without pushing a new
  entry. A missing target is a no-op.

`:bridge` and `:bridge-stream` are directives on literal HTML elements; they
are lifted off the output into `data-insular-bridge-link`,
`data-insular-bridge-form`, and `data-insular-bridge-stream` attributes.

## Salt bridge actions

Salt bridge actions perform requests from any bound event:

| Action | Signature | Behaviour |
|---|---|---|
| `get` | `get(url, target?, swap?)` | GET a URL and swap the response. |
| `post` | `post(url, target?, swap?)` | POST a URL; if the event targets a `<form>`, its `FormData` is sent. |
| `put` | `put(url, target?, swap?)` | PUT request with form data when the event targets a form. |
| `request` | `request({method, url, headers?, body?, target?, swap?})` | Full control over the fetch; a non-string JSON body is sent as JSON with `Content-Type: application/json`. |
| `get.component` | `get.component(url, target?, swap?)` | GET a component fragment (adds `X-Insular-Component: true`). |
| `post.component` | `post.component(url, target?, swap?)` | POST a form to a component-fragment endpoint. |
| `put.component` | `put.component(url, target?, swap?)` | PUT a form to a component-fragment endpoint. |

`request` can use any HTTP method (including DELETE/PATCH) in its config. For
component URLs that return fragments, the backend can use
`ViewEngine::render(...)` to return the component's HTML.

```html
<button @click="get('/about', '.content', 'innerHTML')">Load</button>
<div class="content">…</div>

<button @click="get.component('/card', '.card-slot', 'innerHTML')">
  Load card
</button>

<form @submit.prevent-default='post("/search", "#results", "innerHTML")'>
  <input name="q" />
</form>
```

Targets accept Salt `scope(...)` helpers just like other Salt actions
(`scope('parent')`, `scope('closest', selector)`, etc.).

## Server-Sent Events

`:bridge-stream` opens an `EventSource` for the element's URL:

```html
<div :bridge-stream="/events">Waiting for events…</div>
```

Each SSE message is parsed as a small field payload
`{ "html": "...", "target?": "...", "swap?": "innerHTML" }`. The HTML is
swapped into the element itself (or the target selector, including
`"document"`/`"self"`) using the swap mode and dispatches `insular:render`.
Malformed messages log a console error and are ignored; browsers reconnect SSE
streams automatically. Salt bundles include the stream module only when a page
uses `:bridge-stream`.

## TSX islands and effects

TSX transitions can return a bridge command in the transition outcome:

```tsx
const close = ({ state }: { state: PanelState }) => ({
  state: { ...state, open: false },
  bridge: {
    target: "#panel",
    swap: "innerHTML",
    history: "replace",
    url: "/panel",
  },
});
```

`BridgeCommand` has the shape `{ target: string, swap: string, history: string,
url?: string }`. The runtime performs the request through the shared bridge
executor and swaps the response like a Salt bridge request. A bridge-only
outcome skips the component lifecycle `updated` hook; return
`{ state, bridge, effects }` when both local state and navigation should happen.

For form submissions and custom requests, use the declarative effects in
[components.md `Transition effects](./components.md#transition-effects):

```tsx
import { defineComponent, submitForm } from "@insular/runtime";

const transitions = {
  search: ({ state, props }: { state: State; props: Props }) => ({
    state,
    effects: [
      submitForm({
        url: "/search",
        form: "#search",
        method: "GET",
        target: "#results",
        swap: "innerHTML",
        history: "replace",
        onDone: "loaded",
        onError: "failed",
      }),
    ],
  }),
};
```

`request(options)` and its alias `submitForm(options)` encode a selected form's
named, non-disabled inputs/selects/textareas, preserve repeated field names and
multi-select values in document order, add the CSRF token, send
`X-Insular-Bridge: 1`, optionally use `GET` with a query string, swap into
`target`, update history, and dispatch `onDone` or `onError` reducer actions.
When the selected form has a CSRF token in a hidden `name="csrf_token"` input
or `<meta name="csrf-token">`, it is included automatically; an explicit
`csrfToken` option takes precedence. Bridge effects run after render in
declaration order alongside other effects.

## Backend integration

The host application only needs to serve the requested fragment. For Rust hosts,
`ViewEngine` renders fragments directly:

```rust
let html = engine.render("card", &props)?;
```

- `render_page_with_metadata` and
  `insular::view_engine::metadata_from_html` / `metadata_from_nodes` report
  `bridge_links` and `bridge_stream` usage on `RenderMetadata`; `merge` unions
  both flags.
- The static build and runtime hosts include `bridge.js` in the Salt bundle when
  bridge actions/links/forms are used and `bridge-links.js` only when `:bridge`
  appears; `bridge-stream.js` is added only for `:bridge-stream`. Pages with no
  bridge feature pay no bridge bytes.
- See `examples/backend-axum` for endpoints that return page HTML, component
  fragments, island assets, and SSE streams.

## Bundle inclusion and remounting

Bridge usage is detected from rendered HTML attributes
(`data-insular-bridge-link`, `data-insular-bridge-form`,
`data-insular-bridge-stream`) and from Salt action names in bindings. The
per-page `salt-<hash>.js` bundle includes only the bridge modules needed by that
page; bridge attributes inside HTML-component islands are still collected
because the bridge runtime handles them. Swaps dispatch `insular:render` so
newly inserted bridge links/streams and other client features remount through
the Salt runtime. See [Salt](./salt.md) for the binding syntax and
[Components](./components.md#transition-effects) for the TSX effect table.
