## 16. Worked example (target behavior)


`examples/site` is checked into the repo and is the normative v0.1 fixture: integration tests build it and compare the output tree and bytes. This section mirrors those files.

### `examples/site/insular.json`

```json
{
  "site": { "title": "Acme", "base_url": "https://example.com" },
  "out": "dist",
  "layout": "base",
  "url_style": "pretty",
  "prop_check": "strict"
}
```

### `examples/site/data/nav.json`

```json
[
  { "href": "/", "label": "Home" },
  { "href": "/about/", "label": "About" }
]
```

### `examples/site/pages/index.json`

```json
{
  "title": "Home",
  "users": [
    { "id": 7, "name": "Ada", "avatar_url": "/a.png" },
    { "id": 8, "name": "Grace", "avatar_url": "/g.png" }
  ]
}
```

### `examples/site/pages/index.html`

```html
<link rel="insular-import" href="../components/card.html">

<template slot="aside">
  <aside class="rail">Built with insular.</aside>
</template>

<h1>{{ title }}</h1>
<card :each="(user, i) in users" user="{{ user }}">
  <p>Member #{{ i }}</p>
  <template slot="footer">
    <a href="/users/{{ user.id }}">Profile</a>
  </template>
</card>
```

The config default layout applies, the `<template slot="aside">` fills the layout's `aside` slot, and everything else fills the default slot.

### `examples/site/pages/about.json` and `about.html`

```json
{
  "title": "About",
  "layout": null
}
```

```html
<!DOCTYPE html>
<html lang="en">
  <head>
    <meta charset="utf-8">
    <title>{{ title }} · {{ site.title }}</title>
  </head>
  <body>
    <h1>{{ title }}</h1>
  </body>
</html>
```

`"layout": null` is required: the config default is `base`, and a full-document page cannot use a layout.

### `examples/site/layouts/base.html`

```html
<!DOCTYPE html>
<html lang="en">
  <head>
    <meta charset="utf-8">
    <title>{{ title }} · {{ site.title }}</title>
    <link rel="stylesheet" href="/style.css">
  </head>
  <body>
    <nav>
      <a :each="item in nav" href="{{ item.href }}">{{ item.label }}</a>
    </nav>
    <main>
      <slot></slot>
    </main>
    <slot name="aside"></slot>
  </body>
</html>
```

`title`, `site`, and `nav` are all page props under the merge rule in §7.3.

### `examples/site/components/avatar.html`

```html
<img class="avatar"
     src="{{ user.avatar_url }}"
     alt="{{ user.name }}"
     width="{{ size }}"
     height="{{ size }}">
```

### `examples/site/components/card.html`

```html
<link rel="insular-import" href="./avatar.html">

<article class="card">
  <header class="card__header">
    <avatar user="{{ user }}" size="32"></avatar>
    <h2 class="card__title">{{ user.name }}</h2>
  </header>

  <div class="card__body">
    <slot>No content provided.</slot>
  </div>

  <footer class="card__footer">
    <slot name="footer">
      <small>Default footer</small>
    </slot>
  </footer>
</article>
```

### Output tree

```
examples/site/dist/
├── about/
│   └── index.html
├── index.html
└── style.css
```

### Rendered `dist/index.html` (shape)

```html
<!DOCTYPE html>
<html lang="en">
  <head>
    <meta charset="utf-8">
    <title>Home · Acme</title>
    <link rel="stylesheet" href="/style.css">
  </head>
  <body>
    <nav>
      <a href="/">Home</a><a href="/about/">About</a>
    </nav>
    <main>
      <h1>Home</h1>
      <article class="card">
        <header class="card__header">
          <img class="avatar" src="/a.png" alt="Ada" width="32" height="32">
          <h2 class="card__title">Ada</h2>
        </header>
        <div class="card__body">
          <p>Member #0</p>
        </div>
        <footer class="card__footer">
          <a href="/users/7">Profile</a>
        </footer>
      </article><article class="card">
        <!-- same shape for Grace -->
      </article>
    </main>
    <aside class="rail">Built with insular.</aside>
  </body>
</html>
```

Whitespace follows the source exactly: the slot's surrounding indentation and the page's own newlines are concatenated verbatim, `:each` repeats only the element, and the `nav` links therefore sit adjacent. The block above is schematic; the test asserts the bytes produced by `Site::build`, not this sketch.

### Rust API (0.2)

```rust
use insular::Renderable;
use insular::value;

insular::components!("components" as ui);

fn main() {
    let users = value![
        { "id" => 7, "name" => "Ada", "avatar_url" => "/a.png" },
        { "id" => 8, "name" => "Grace", "avatar_url" => "/g.png" },
    ];

    let html = ui::Page::new()
        .title("Team")
        .users(users)
        .render();

    println!("{html}");
}
```

---

