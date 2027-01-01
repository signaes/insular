## 19. Salt — lightweight client-only interactivity


Salt is a small client-only layer for adding interactions to regular HTML elements. It sits alongside the Elm-style islands rather than replacing them.

### 19.1 Principles

- Salt bindings are written directly on HTML elements in `.html` templates.
- Salt is **standalone**: it does not import the island runtime.
- Salt **only ships on pages that use it**; salt-only pages load no island code.
- Salt and islands communicate through native browser `CustomEvent`s.
- **Bridge** is a salt sublayer for HTTP requests (HTMX/Hotwire-style) that can be triggered by any salt event.
- The HTML template remains the source of truth; salt attributes are transformed at build time.

### 19.2 Scope for v1

| In v1 | Deferred |
|---|---|
| `@event[filter]` bindings on regular HTML elements | Bindings on component invocations (`<card @click=…>`) |
| Built-in actions: `toggle`, `toggle-exclusive`, `show`, `hide`, `add-class`, `remove-class`, `set-attr`, `set-url`, `send` | Custom user-defined actions |
| Bridge actions: `get`, `post`, `request` | Navigation keys, automatic triggers (`@load`, `@visible`) |
| `scope(kind, selector?)` target helper with `parent`, `closest`, `children`, `siblings` | More scope kinds |
| Modifiers: `.prevent-default`, `.stop-propagation`, `.stop-immediate-propagation` | `.once`, `.passive`, `.capture`, click modifiers |
| Keyboard/modifier filters | Navigation keys |
| Per-page `salt-<hash>.js` bundles, tree-shaken to used features | — |
| Salt outside islands, inside non-island components, and inside island templates | — |

### 19.3 Attribute namespace

All insular-emitted data attributes use the `data-insular-*` prefix:

- `:island` emits `data-insular-island` and `data-insular-props`.
- Salt emits `data-insular-salt-<event>`.

This replaces the earlier `data-insular-island` / `data-insular-props` names.

### 19.4 Syntax

```text
@event.modifier1.modifier2[filter1,filter2]="action(arg1, arg2)"
```

Rules:

- `event` is any DOM event name.
- Modifiers are dot-separated and come after the event name.
- Filters are comma-separated and are **always arrays**, even for one item.
- Filters must not contain whitespace because they live in the attribute name.
- Brackets are optional when there are no filters.
- Actions use function-call syntax with positional arguments.
- A binding must have at least one modifier or one action.

Examples:

```html
<button @click="toggle('.menu', 'open')">Menu</button>
<a href="/" @click.prevent-default>Home</a>
<form @submit.prevent-default="send('.form', 'save')">…</form>
<input @keydown.prevent-default[ctrl,s]="send('.editor', 'save')">
<button @click="get('/partials/menu.html', '#menu', 'innerHTML')">Load menu</button>
<form @submit.prevent-default="post('/api/contact', '#result')">…</form>
<button @click="request({'method': 'DELETE', 'url': '/api/items/1', 'target': '#item-1', 'swap': 'outerHTML'})">Delete</button>
```

### 19.5 Emitted HTML

The analyzer transforms each `@event` attribute into a `data-insular-salt-<event>` attribute containing compact JSON:

```text
data-insular-salt-click='{"m":[],"f":[],"a":["toggle",".menu","open"]}'
```

Keys:

- `m` — modifiers array
- `f` — filters array
- `a` — action array: `[name, ...args]`

### 19.6 Built-in actions

| Action | Signature | Behavior |
|---|---|---|
| `toggle` | `toggle(selector, className)` | Toggle `className` on every matching element. |
| `toggle-exclusive` | `toggle-exclusive(group, target, className)` | Exclusive toggle: open the trigger's item (`target`) and close every other member of `group`; clicking the open item closes it, so at most one member carries `className`. |
| `show` | `show(selector)` | Remove the `hidden` attribute. |
| `hide` | `hide(selector)` | Set the `hidden` attribute. |
| `add-class` | `add-class(selector, className)` | Add `className`. |
| `remove-class` | `remove-class(selector, className)` | Remove `className`. |
| `set-attr` | `set-attr(target, name, value, off?)` | Set `name` to `value` on every matching element; with `off`, toggle between `value` and `off` (an empty `off` removes the attribute). |
| `set-url` | `set-url(url, mode)` or `set-url(target, attr, mode)` | Reflect state in the browser URL without navigating: writes a static literal `url`, or reads `attr` from the first resolved target with a non-empty value, through `history.replaceState` (`replace`) or `history.pushState` (`push`). |
| `send` | `send(selector, kind, ...payload)` | Dispatch `CustomEvent('insular:message', { detail: { kind, payload }, bubbles: true })` on every matching element. |
| `get` | `get(url, target?, swap?)` | Fetch `url` with `GET` and insert the response HTML into `target`. |
| `post` | `post(url, target?, swap?)` | Fetch `url` with `POST` and insert the response HTML into `target`. On a `<form>` trigger, sends `FormData` automatically. |
| `request` | `request(options)` | Escape hatch: `options` is a JSON object with `method`, `url`, `target`, `swap`, `body`, `headers`. |

Action arguments arrive as JSON parsed from the salt binding attribute, so every
action validates them before touching the DOM or network. Required string
arguments (`url`, `className`, `kind`) must be strings; `url`, `className` and
`kind` must be non-empty. Selector arguments must be a selector string, an array
of strings, a `scope(...)` target, or omitted where the action defaults to the
trigger (`hide`, `show`; bridge `target` and `swap` are optional). Non-string
optional values such as `swap` or `off` are rejected. Invalid bindings log one
`insular: <action>: ...` error that names the action and each bad argument, and
the action does nothing (no DOM change, request, or event dispatch).

`selector` may be:

- A string selector (resolved with `document.querySelectorAll`).
- An array of string selectors (deduplicated across selectors).
- A `scope(kind, selector?)` target resolved relative to the triggering element.

`scope` kinds:

| Kind | Without selector | With selector |
|---|---|---|
| `parent` | Direct parent element of the trigger. | First ancestor starting from the direct parent that matches the selector. |
| `closest` | The trigger element itself. | First ancestor starting from the trigger (including the trigger) that matches the selector. |
| `children` | All direct children of the trigger. | Direct children of the trigger that match the selector. |
| `siblings` | All siblings of the trigger (excluding itself). | Siblings of the trigger that match the selector. |

`send` examples:

- `send('.form', 'save')` → `{ kind: 'save', payload: [] }`
- `send('.tabs', 'select', 'tab-1')` → `{ kind: 'select', payload: ['tab-1'] }`
- `send(['.menu', '.overlay'], 'close')` → `{ kind: 'close', payload: [] }` to both, deduped
- `send(scope('parent', '.menu'), 'close')` → sends to the closest `.menu` ancestor of the trigger

### 19.6.1 Scope helper

`scope(kind, selector?)` is a build-time target that resolves relative to the element that fired the event. It is encoded into the emitted JSON as `{"_salt_scope":{"kind":"...","selector":"..."}}` and resolved at runtime through a small per-kind registry.

Examples:

```html
<button @click="toggle(scope('parent', '.menu'), 'open')">Open parent menu</button>
<button @click="send(scope('siblings'), 'select')">Select siblings</button>
<button @click="add-class(scope('children', '.item'), 'active')">Activate children</button>
<button @click="toggle-exclusive('.accordion .item', scope('closest', '.item'), 'item--open')">Open panel</button>
<button @click="set-attr('self', 'aria-expanded', 'true', 'false')">Details</button>
<a href="?product=desk" @click.prevent-default="set-url('self', 'href', 'replace')">Desk</a>
```

Only the scope kinds used on a page are included in its salt bundle; each kind is a separate ESM module for tree-shaking.

### 19.6.2 Bridge sublayer

Bridge actions fetch HTML from the server and swap it into the DOM. They are part of salt so any salt event can trigger them:

```html
<button @mouseover="get('/preview.html', '#tooltip', 'innerHTML')">Hover me</button>
```

**Target resolution:**

- `self` or omitted → the element that owns the binding (`event.currentTarget`).
- `document` → `document.body`.
- Any other string or array → passed to `document.querySelectorAll` and deduplicated.

**Swap values:**

| Value | Behavior |
|---|---|
| `innerHTML` | Replace the target's inner HTML. |
| `outerHTML` | Replace the target itself. |
| `append` | Insert after the target's last child. |
| `prepend` | Insert before the target's first child. |
| `none` | Do not insert; useful for no-UI server side effects. |

**Loading indicator:**

While a bridge request is in flight, the target receives `data-insular-bridge-requesting`. The attribute is removed when the request completes or fails.

**Error handling:**

On network or HTTP error, bridge dispatches `CustomEvent('insular:bridge-error', { detail: { url, error, response? }, bubbles: true })` on the target.

**Hydration:**

After inserting HTML, bridge dispatches `CustomEvent('insular:render', { bubbles: true })` on the target so salt and islands can re-bind newly introduced markup.

**Bridge links and forms:**

`:bridge` on `<a>` or `<form>` accepts a JSON config `{ target?, swap?, history? }`. `history` is `push`, `replace`, or `none`; links default to `push` and forms to `none`. A successful swap updates the URL with `history.pushState`/`replaceState` (storing `target`/`swap` in the entry state); a failed request leaves the URL unchanged. On `popstate`, the bridge re-requests the current address bar URL with `X-Insular-Bridge: 1` and swaps the recorded target/swap without pushing again; missing targets are no-ops.

### 19.7 Modifiers

Modifiers run after filters match and before the action.

| Modifier | Effect |
|---|---|
| `.prevent-default` | `event.preventDefault()` |
| `.stop-propagation` | `event.stopPropagation()` |
| `.stop-immediate-propagation` | `event.stopImmediatePropagation()` |

Modifiers may appear alone (`@click.stop-propagation`).

### 19.8 Filters

Filter vocabulary for v1:

- **Keys:** `esc`, `enter`, `space`, `tab`, `up`, `down`, `left`, `right`, `backspace`, `del`, plus any single character `a`–`z`, `0`–`9`.
- **Modifiers:** `ctrl`, `alt`, `shift`, `meta`.

Rules:

- Filters are always arrays.
- Named keys map to DOM `event.key` values.
- Character keys are matched case-insensitively.
- Modifiers match DOM modifier flags.
- All filters in one binding are AND-ed.

Examples:

```html
<input @keydown[esc]="send('.modal', 'close')">
<input @keydown[ctrl,s]="send('.editor', 'save')">
```

### 19.9 Event listener model

- Salt attaches one listener per element per event.
- The runtime scans `data-insular-salt-*` attributes and binds handlers at `salt.mount(scope)`.
- `salt.mount(document)` runs on page load.
- The island runtime calls `salt.mount(root)` after each render so bindings are re-attached.
- Old handlers are tracked per element and removed before re-binding.

### 19.10 Module structure

```
js/salt/
├── src/
│   ├── core.ts          # scan, bind, unbind
│   ├── bridge.ts        # shared bridge request/swap/hydrate logic
│   ├── targets.ts       # selector / self / document / scope resolution
│   ├── scopes.ts        # scope target types and discriminator
│   ├── actions/
│   │   ├── toggle.ts
│   │   ├── toggle-exclusive.ts
│   │   ├── show.ts
│   │   ├── hide.ts
│   │   ├── add-class.ts
│   │   ├── remove-class.ts
│   │   ├── set-attr.ts
│   │   ├── set-url.ts
│   │   ├── send.ts
│   │   ├── get.ts
│   │   ├── post.ts
│   │   └── request.ts
│   ├── modifiers/
│   │   ├── prevent-default.ts
│   │   ├── stop-propagation.ts
│   │   └── stop-immediate-propagation.ts
│   ├── filters/
│   │   └── keyboard.ts
│   └── scopes/
│       ├── parent.ts
│       ├── closest.ts
│       ├── children.ts
│       └── siblings.ts
```

The build scans each rendered page, collects the used actions, modifiers, and scope kinds, and emits a per-page `salt-<hash>.js` bundle containing `core` plus only the feature modules used on that page. Pages with identical usage share a bundle; pages with no salt emit no salt script. Bridge ships `bridge.ts` plus the used bridge actions whenever `get`, `post`, or `request` appears on a page.

### 19.11 Salt ↔ islands

- Salt `send` dispatches `CustomEvent('insular:message', { detail: { kind, payload }, bubbles: true })`.
- Islands receive it through their own `Listen.on('insular:message', …)`.
- Bridge dispatches `CustomEvent('insular:render', { bubbles: true })` on the target after swapping HTML, so salt and islands re-bind newly introduced markup.
- Bridge dispatches `CustomEvent('insular:bridge-error', { detail: { url, error, response? }, bubbles: true })` on the target when a request fails.
- Islands can emit arbitrary `CustomEvent`s; salt does not listen to them in v1.

### 19.12 Directives

- **Remove `:text`.** Interpolation (`{{ }}`) covers the same use case.
- **Keep `:html`** as the explicit raw escape hatch.

### 19.13 Testing and size budget

- The salt runtime has its own Vitest suite under `js/salt/tests/`.
- The generated `salt-<hash>.js` bundles are validated by the Rust build pipeline:
  - `salt_assets::generate_bundle` produces valid JavaScript (parsed with `oxc_parser`).
  - The bundle runs to completion under Deno with a minimal DOM mock.
  - A size budget is enforced by `js/salt/scripts/check-size.sh` (22 KiB raw, 12 KiB gzipped for the worst-case full bundle including bridge and all scope kinds).
- `insular test` generates `.snapshot.salt.js` for any fixture whose rendered HTML contains salt bindings, catching regressions in the bundle generator.
- `insular gallery` renders salt-enabled component previews by injecting the tree-shaken salt bundle inline before `</body>`.
