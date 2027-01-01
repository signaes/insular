# insular patterns cookbook

Agent-oriented quick reference. Use this to answer "how do I do X in insular?"
without re-deriving the syntax. Each pattern includes the file layout, the
minimal source, and the gotchas that waste tokens.

## Quick lookup

| I need to… | See pattern |
|---|---|
| Put content in a layout | [Page with named slot](#page-with-a-named-slot) |
| Make a reusable card/button | [Card with slots](#card-with-slots) |
| Pass `class`/`id` through a component | [Forward attributes](#forward-attributes-to-the-root) |
| Scope a component's CSS | [Local CSS scope](#local-css-scope) |
| Render a list from JSON records | [Collection list](#render-a-collection-list) |
| Generate `/post/:slug/` pages | [Dynamic route](#dynamic-route-with-sidecar) |
| Toggle a class on click | [Toggle on click](#toggle-a-class-on-click) |
| Show/hide an element | [Show and hide](#show-and-hide) |
| Handle a keyboard key | [Keyboard shortcut](#keyboard-shortcut) |
| Add client-side state | [Counter island](#counter-island) |
| Render from an axum handler | [axum page](#render-a-page-from-axum) |
| Return a component from an endpoint | [Component partial](#component-partial) |
| Render an email | [Welcome email](#welcome-email) |

---

## Layouts

### Page with a named slot

`layouts/base.html`:

```html
<header><slot name="header"></slot></header>
<main><slot></slot></main>
```

`pages/about.html`:

```html
<template slot="header"><h1>{{ title }}</h1></template>
<p>{{ description }}</p>
```

`insular.json`:

```json
{ "layout": "base" }
```

**Gotcha:** top-level `<template slot="...">` only works when a layout is
selected. A full-document page (`<!DOCTYPE html>` root) cannot use a layout.

---

## Components

### Card with slots

`components/card.html`:

```html
<article class="card">
  <div class="card__body"><slot></slot></div>
  <footer><slot name="footer"></slot></footer>
</article>
```

Usage:

```html
<link rel="insular-import" href="{{ components('card.html') }}">
<card>
  <p>Body</p>
  <template slot="footer"><a href="/more">More</a></template>
</card>
```

**Gotcha:** `<slot>` fallback content renders only when the slot is empty.
Whitespace-only caller content counts as empty, so a component that declares
only named slots accepts whitespace and comments between its tags and rejects
any other default content with `` component `<name>` has no default `<slot>` ``.

### Forward attributes to the root

Attributes on the component tag are forwarded to the root element. `class` and
`style` merge instead of replace.

`components/button.html`:

```html
<button class="btn"><slot></slot></button>
```

Usage:

```html
<button class="btn-primary" id="save">Save</button>
```

Rendered:

```html
<button class="btn btn-primary" id="save">Save</button>
```

### Local CSS scope

Add `<name>.config.json` next to `<name>.html` to prefix its CSS selectors.

```
components/
  button.html
  button.css
  button.config.json
```

`button.config.json`:

```json
{ "css": { "scope": "local" } }
```

`button.css`:

```css
.btn { background: black; color: white; }
```

**Gotcha:** scope only affects the component's own root elements and its
`.css` file. Forwarded classes from the caller are not scoped. An invalid
`config.json` (unknown keys, wrong types, or an unknown scope) fails analysis
with a located diagnostic instead of falling back to global scope.

---

## Data

### Render a collection list

`collections/team/a.json`:

```json
{ "name": "Ada", "role": "Engineer" }
```

`pages/team.html`:

```html
<ul>
  <li :each="member in collections.team">{{ member.name }} — {{ member.role }}</li>
</ul>
```

**Gotcha:** the collection name is the parent directory name (`team`), not the
file name. Records sort by path.

### Dynamic route with sidecar

```
pages/
  post/
    [slug].html
    [slug].json
```

`[slug].html`:

```html
<h1>{{ title }}</h1>
```

`[slug].json`:

```json
{
  "records": [
    { "slug": "hello", "title": "Hello" },
    { "slug": "deep-dive", "title": "Deep dive" }
  ]
}
```

Build output: `/post/hello/index.html`, `/post/deep-dive/index.html`.

**Gotcha:** every record must contain the route parameter (`slug` here). The
parameter name must match the file stem exactly (`[slug]` → `slug`).

### Page sidecar props

`pages/about.json` next to `pages/about.html`:

```json
{ "title": "About", "author": "Ada" }
```

Use inside `about.html` as `{{ title }}` and `{{ author }}`.

---

## Salt

### Toggle a class on click

```html
<button @click="toggle('.menu', 'open')">Menu</button>
<ul class="menu">…</ul>
```

### Show and hide

```html
<button @click="show('.alert')">Show</button>
<button @click="hide('.alert')">Hide</button>
<div class="alert" hidden>Alert</div>
```

`show` removes `hidden`; `hide` adds it.

### Keyboard shortcut

```html
<button @keydown[esc]="hide('.modal')">Close</button>
```

**Gotcha:** filters use brackets and comma-separated values:
`@keydown[ctrl, s]`. Modifiers use dots: `@click.prevent-default`.

---

## Islands

### Counter island

`components/counter.html`:

```html
<button @click="send('.count', 'increment')">
  Count: <span class="count">{{ count }}</span>
</button>
```

`components/counter.js`:

```javascript
export function init({ props, emit }) {
  let count = props.count ?? 0;

  emit.listen('increment', () => {
    count += 1;
    emit.patch('.count', count);
  });

  return { count };
}
```

Usage:

```html
<link rel="insular-import" href="{{ components('counter.html') }}">
<counter :island="counter" count="{{ 0 }}"></counter>
```

**Gotcha:** `:island="counter"` makes the component an island named `counter`.
The island name and the tag name do not have to match, but each island name
must be unique on the page.

---

## Backend

### Render a page from axum

```rust
use axum::{extract::State, response::Html};
use insular::{Props, ViewEngine};
use std::sync::Arc;

#[derive(Clone)]
struct AppState {
    engine: Arc<ViewEngine>,
}

async fn about(State(state): State<AppState>) -> Result<Html<String>, String> {
    state
        .engine
        .render_page("about", &Props::new(), None)
        .map(Html)
        .map_err(|e| e.to_string())
}
```

### Component partial

```rust
use insular::{Props, Value, ViewEngine};

fn card_html(engine: &ViewEngine, title: &str) -> Result<String, String> {
    let mut props = Props::new();
    props.insert("title".to_string(), Value::from(title));
    engine.render("card", &props).map_err(|e| e.to_string())
}
```

---

## Email

### Welcome email

`emails/welcome.html`:

```html
<email-container>
  <email-section>
    <email-text>Hi {{ name }},</email-text>
    <email-button href="{{ cta_url }}">Get started</email-button>
  </email-section>
</email-container>
```

CLI:

```sh
insular email render emails/welcome.html \
  --props '{"name":"Ada","cta_url":"https://example.com"}' \
  --out dist/welcome.html
```

`emails/welcome.tsx` may use the same markup with `defineEmail` from
`@insular/email` (see the email guide for the email-safe TSX subset).

**Gotcha:** built-in `email-*` components auto-import. User components still
need `<link rel="insular-import" href="...">`.

---

## Common pitfalls

- **Unknown tag renders literally.** If `<my-button>` shows up as `<my-button>`
  in output, the import is missing or misspelled.
- `:html` emits raw HTML; everything else is escaped by default.
- `data-insular-*` attributes only appear when islands, salt, or bridge are
  used. They are stripped by `insular-email`.
- A component directory (`components/card/card.html`) wins over a flat file
  only if the flat file does not exist.
