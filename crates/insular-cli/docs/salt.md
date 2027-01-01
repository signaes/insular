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
| `toggle-exclusive` | `toggle-exclusive('.accordion .item', scope('closest', '.item'), 'item--open')` | Toggle a class on the trigger's item within a single-open group. |
| `show` | `show('.menu')` | Remove `hidden` attribute. |
| `hide` | `hide('.menu')` | Set `hidden` attribute. |
| `add-class` | `add-class('.menu', 'open')` | Add a class. |
| `remove-class` | `remove-class('.menu', 'open')` | Remove a class. |
| `set-attr` | `set-attr('.panel', 'aria-expanded', 'true', 'false')` | Set an attribute, or toggle between two values (empty off value removes it). |
| `set-url` | `set-url('self', 'href', 'replace')` | Reflect state in the browser URL without navigating (`replace` or `push`). |
| `send` | `send('.menu', 'open')` | Dispatch `Insular.salt:open` to matched elements. |

### Action argument validation

Arguments in a binding are parsed from the `data-insular-salt-*` JSON, so every
built-in action validates its arguments before touching the DOM or starting a
request:

- Required string arguments such as `url`, `className`, and `kind` must be
  strings; `url`, `className`, and `kind` must be non-empty.
- Selector arguments must be a selector string, an array of selector strings, a
  `scope(...)` target, or omitted where the action defaults to the trigger
  (`hide`, `show`; bridge `target` and `swap` are optional).
- Optional values such as `swap` and `off` must be strings when present.
  `set-attr`, `set-url`, `toggle-exclusive`, and `request` apply the same
  argument checks described below.

An invalid binding logs one `insular: <action>: ...` error naming the action
and every bad argument, and the action does nothing: no DOM mutation, no
bridge request, and no event dispatch. Missing required arguments are reported
the same way instead of reaching DOM or fetch APIs with `undefined` or
non-string values.

### Attribute action

`set-attr(target, name, value, off?)` writes an HTML attribute on every
resolved target:

- With three arguments, it sets `name` to `value`.
- With four arguments, it toggles the pair: when the attribute currently equals
  `value`, it writes `off`; otherwise it writes `value`. When `off` is the
  empty string `''`, the attribute is removed instead of written.
- `target` follows the normal selector, `self`/`document`, selector-list, and
  `scope(...)` rules. `name`, `value` and `off` are static strings; a missing
  or non-string name, or a non-string value or `off`, logs an error and is a
  no-op. A target that matches nothing is a no-op.

```html
<button
  aria-expanded="false"
  @click="set-attr('self', 'aria-expanded', 'true', 'false')"
>
  Details
</button>
<div class="panel">…</div>
```

The attribute can drive styling or behavior with a CSS attribute selector such
as `[aria-expanded="true"] + .panel`. Use a scope target to reach another
element, for example
`set-attr(scope('closest', '.disclosure'), 'data-open', 'true', '')`.

### URL action

`set-url` reflects a state change in the browser URL without navigating. It has
two forms:

- `set-url(url, mode)` writes a static literal `url`.
- `set-url(target, attr, mode)` reads `attr` (for example `href` or a
  `data-` attribute) from the resolved target at event time. The first target
  with a non-empty value supplies the URL; missing targets or attributes are a
  no-op.

`mode` is `'replace'` (calls `history.replaceState`) or `'push'` (calls
`history.pushState`). `target` follows the normal selector, `self`/`document`,
selector-list, and `scope(...)` rules. Arguments are static, so a per-row URL is
read from the trigger or its scope target at event time rather than
interpolated. An invalid mode or non-string URL/attribute name logs an error
and is a no-op; when no URL resolves or `history` is unavailable, the action
does nothing.

```html
<a href="?product=desk" @click.prevent-default="set-url('self', 'href', 'replace')">
  Desk
</a>
<button @click="set-url('?tab=details', 'push')">Details</button>
<div class="card" data-url="?product=chair">
  <button @click="set-url(scope('closest', '.card'), 'data-url', 'push')">
    Chair
  </button>
</div>
```

### Exclusive toggle groups

`toggle-exclusive(group, target, className)` toggles `className` on the
trigger's own item while keeping at most one member of the group open:

- `group` is a selector or array of selectors matching every member of the
  group (resolved and deduplicated like the selector arguments above; use a
  scoped CSS selector such as `.accordion .item` when a page has more than one
  group).
- `target` is the trigger's own item, resolved through the normal target and
  scope rules. Use `scope('closest', '.item')` to pick the item containing the
  trigger; if `target` resolves to several elements, the first is the item. If
  no item matches, the action is a no-op.
- `className` is the class that marks an open member.

When the item does not carry `className`, the action adds it to the item and
removes it from every other member of the group. When the item already carries
`className`, the action removes it from the item. At most one group member
carries `className` after any click. If the group matches no elements, the item
still toggles; a missing or empty `className` logs an error and is a no-op.

```html
<div class="accordion">
  <div class="item">
    <button
      @click.prevent-default="toggle-exclusive('.accordion .item', scope('closest', '.item'), 'item--open')"
    >
      First panel
    </button>
    <div class="panel">…</div>
  </div>
  <div class="item">
    <button
      @click.prevent-default="toggle-exclusive('.accordion .item', scope('closest', '.item'), 'item--open')"
    >
      Second panel
    </button>
    <div class="panel">…</div>
  </div>
</div>
```

Only pages that use `toggle-exclusive` include its module and the scope helpers
referenced by its arguments.

## Bridge actions

Bridge actions fetch from the server. They send `X-Insular-Bridge: 1` so the
backend can return a fragment instead of a full page. See the
[Bridge requests, fragments, and streams guide](./bridge.md) for the full
contract, headers, events, TSX bridge effects and backend integration.

```html
<a href="/about" :bridge>About</a>

<button @click="get('/about', '.content', 'innerHTML')">Load</button>
<div class="content">…</div>
```

| Action | Example | Meaning |
|---|---|---|
| `get` | `get(url, target?, swap?)` | GET a URL and swap the response. |
| `post` | `post(url, target?, swap?)` | POST a form or body. |
| `request` | `request({method, url, ...})` | Full control over the fetch (any HTTP method, headers and body). |
| `get.component` | `get.component(url, target?, swap?)` | GET a server-rendered component fragment (sends `X-Insular-Component: true`). |
| `post.component` | `post.component(url, target?, swap?)` | POST a form to a component-fragment endpoint. |
| `put.component` | `put.component(url, target?, swap?)` | PUT a form to a component-fragment endpoint. |

`swap` can be `innerHTML`, `outerHTML`, `append`, `prepend`, or `none`.

### Bridge links and forms

`:bridge` turns an `<a href>` or a `<form action>` into an intercepted bridge
request. Its value is a JSON config object:

```html
<a href="?product=desk" :bridge='{"target":"#panel","swap":"innerHTML","history":"push"}'>
  Desk
</a>
<form action="/search" method="get" :bridge='{"target":"#results","history":"replace"}'>
  <input name="q" />
</form>
```

| Field | Values | Default |
|---|---|---|
| `target` | Selector, selector list, `self`, or `document` | `document` |
| `swap` | `innerHTML`, `outerHTML`, `append`, `prepend`, `none` | `innerHTML` |
| `history` | `push`, `replace`, `none` | `push` for links, `none` for forms |

A bridge link or form updates the browser URL to the requested URL only after a
successful swap: `push` calls `history.pushState`, `replace` calls
`history.replaceState`, and `none` leaves the URL untouched. A failed request
leaves the URL as it was. Invalid config values log an error and fall back to the
defaults.

On `popstate` (back/forward), the bridge re-requests the URL now in the address
bar with the `X-Insular-Bridge: 1` header and swaps using the `target`/`swap`
recorded in `history.state` for that entry (or the defaults when none was
recorded), without pushing a new entry. A target that no longer exists is a
no-op instead of an error. See the [Bridge guide](./bridge.md) for target
resolution, SSE payloads, TSX bridge effects and backend metadata.

## Server-Sent Events

Use `:bridge-stream` to consume SSE endpoints:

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

Bindings inside an island root (`data-insular-island`) belong to the island
runtime when they use the compact TSX shape: an action list without `m` or `f`
fields. The scanners do not collect those compact bindings from island
subtrees, so a page whose only salt attributes are TSX island transitions ships
no Salt bundle, and the Salt runtime silently skips them on mount when a page
also uses HTML-component salt bindings. Canonical `m`/`f` bindings inside
HTML-component islands are still collected and run by the Salt runtime. Bridge
link, bridge form, and bridge stream attributes inside islands are still
collected because the bridge runtime handles them.
