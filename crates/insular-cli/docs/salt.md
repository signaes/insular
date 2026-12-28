# Salt

Salt is a lightweight sprinkle interactivity layer. It lets you add behavior to
plain HTML without writing a full island module.

## Binding syntax

Bind a browser event to an action with `@<event>[filters]`:

```html
<button @click="toggle('.menu', 'open')">Toggle</button>
<button @keydown[esc]="hide('.menu')">Close on Esc</button>
<button @keydown[ctrl, s]="send('.form', 'save')">Save</button>
```

Actions receive selectors and payloads. Selectors can be scoped:

```html
<button @click="toggle(scope('parent', '.menu'), 'open')">
  Toggle parent menu
</button>
```

## Built-in actions

| Action | Example | Meaning |
|---|---|---|
| `toggle` | `toggle('.menu', 'open')` | Toggle a class on matched elements. |
| `show` | `show('.menu')` | Remove `hidden` attribute. |
| `hide` | `hide('.menu')` | Set `hidden` attribute. |
| `add-class` | `add-class('.menu', 'open')` | Add a class. |
| `remove-class` | `remove-class('.menu', 'open')` | Remove a class. |
| `send` | `send('.menu', 'open')` | Dispatch `Insular.salt:open` to matched elements. |

## Bridge actions

Bridge actions fetch from the server. They send `X-Insular-Bridge: 1` so the
backend can return a fragment instead of a full page.

```html
<a href="/about" :bridge>About</a>

<button @click="get('/about', '.content', 'innerHTML')">Load</button>
<div class="content">…</div>
```

| Action | Example | Meaning |
|---|---|---|
| `get` | `get(url, target?, swap?)` | GET a URL and swap the response. |
| `post` | `post(url, target?, swap?)` | POST a form or body. |
| `put` | `put(url, target?, swap?)` | PUT request. |
| `delete` | `delete(url, target?, swap?)` | DELETE request. |
| `patch` | `patch(url, target?, swap?)` | PATCH request. |
| `request` | `request({method, url, ...})` | Full control over the fetch. |

`swap` can be `innerHTML`, `outerHTML`, `append`, `prepend`, or `none`.

## Server-Sent Events

Use `:bridge-stream` or the `stream` action to consume SSE endpoints:

```html
<div :bridge-stream="/events">Waiting…</div>
```

Each SSE message replaces or appends to the element depending on the event
payload.

## Modifiers

Modifiers are separate attributes that call DOM event methods:

```html
<button @click.prevent-default="send('.form', 'save')">Save</button>
<button @click.stop-propagation="toggle('.menu')">Toggle</button>
```

Available modifiers:

- `prevent-default`
- `stop-propagation`
- `stop-immediate-propagation`

A binding with only modifiers and no action is valid and only affects the
event.

## Event dispatch format

`send(selector, kind, ...payload)` dispatches `Insular.salt:{kind}` with:

```json
{ "kind": "open", "payload": [] }
```

Multiple selectors can be passed as an array:

```html
<button @click="send(['.menu', '.overlay'], 'close')">Close all</button>
```

## Tree-shaking

The build scans every page for salt usage and emits a `salt-<hash>.js` bundle
that includes only the actions and modifiers actually used on that page.

```mermaid
flowchart LR
    A[Scan page HTML] --> B{salt used?}
    B -->|yes| C[Collect actions + modifiers]
    B -->|no| D[skip bundle]
    C --> E[Emit salt-<hash>.js]
```

Rendering hosts that serve live pages use the same scanners and bundle
generator through `insular::salt_assets` and
`insular::view_engine::metadata_from_nodes` / `metadata_from_html`, all
available without the `site` feature. `bundle_name` returns the deterministic
`salt-<hash>.js` name, `generate_bundle` returns the tree-shaken body the static
build writes, and `inject_salt_script` / `inject_salt_script_nodes` add the
script tag to rendered HTML or a `mrk::Node` tree. An empty usage yields an
empty bundle and no tag.
