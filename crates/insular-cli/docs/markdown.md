# Components in markdown

Markdown content pages under `content/` can use Insular components with the
same authoring syntax as HTML pages. Raw HTML is passed through by the markdown
renderer, so a `<link rel="insular-import">` line plus component tags are
analyzed and expanded exactly like a page under `pages/`.

## Example

`components/card/card.html`:

```html
<article class="card">
  <h2>{{ title }}</h2>
  <div class="card__body"><slot></slot></div>
  <footer><slot name="footer"></slot></footer>
</article>
```

`content/demo.md`:

```markdown
---
title: Demo
count: 3
---

# Demo page

<link rel="insular-import" href="{{ components('card/card.html') }}">
<link rel="insular-import" href="{{ components('counter/counter.html') }}">

<card title="{{ title }}">
  <p>Child paragraph.</p>
  <template slot="footer"><small>Footer note</small></template>
</card>

<counter :island="counter" count="{{ count }}">
</counter>
```

`insular build` renders the component with the same props, default and named
slots, `:if`/`:each` directives, forwarded attributes, islands, salt bindings,
and asset links as the equivalent HTML page. Components referenced only from
markdown have their sibling CSS/JS assets emitted, and island components get
their `islands/` assets and script tags.

## Rules

- Put `<link rel="insular-import" href="...">` lines on their own lines at the
  top of the markdown body, before the content. Prefer the build-time path
  helper `href="{{ components('card/card.html') }}"`: the path is relative to
  the site's `components/` directory (or an alias from `insular.json`), so the
  page can move to any depth without breaking the import. The relative form
  (`href="../components/card/card.html"`) still works but depends on where the
  markdown file sits.
- Write component tags as raw HTML, with the opening tag on its own line when
  the component is a block:

  ```markdown
  <card title="Hello">
    <p>Children</p>
  </card>
  ```

  Keep the opening tag on one line. A blank line ends a raw HTML block in
  CommonMark; if you want markdown syntax rendered inside a component's
  children, separate the opening tag, the markdown content, and the closing tag
  with blank lines. A multi-line or inline component tag can be split by
  markdown into unbalanced HTML and is reported with a hint.
- Component tags resolve only through explicit imports, the same rule as HTML
  pages. A tag that is not imported stays literal HTML.
- A component that declares only named slots and no default `<slot>` cannot be
  invoked as a raw HTML block: the newline and indentation between its tags
  count as default-slot content, and `insular check` reports
  `` component `<name>` has no default `<slot>` ``. Give the component a
  default `<slot>` (it renders that whitespace, which is invisible) or keep
  the invocation's tags adjacent on the same line.
- Markdown body text and component props are interpolated and prop-checked
  with the same `prop_check` setting as HTML pages (strict by default). The
  page props come from frontmatter, the sidecar, `data/`, and `site`.
- Code stays literal: fenced and indented code blocks, inline code spans, and
  `<pre>`/`<code>` elements are never interpolated, prop-checked, or expanded
  as components, so samples such as `{{ item.name }}` or Go templates render
  exactly as written.

## Diagnostics

`insular check` analyzes the markdown body with the same analyzer as an HTML
page and reports problems with the markdown file and line:

- an import that cannot be loaded is reported as `unknown component` at the
  import line;
- an invalid prop (for example, the same prop set twice) or a malformed
  directive expression is reported at the component line;
- malformed HTML in a component block is reported as a markdown HTML error at
  the offending line;
- under `"prop_check": "strict"`, a missing page prop used in a component prop
  or markdown expression is reported at its markdown line.

## ViewEngine

`ViewEngine::render_content` runs the same markdown component expansion. The
component imports resolve relative to the content file and against configured
aliases, and the returned `RenderMetadata` reports islands and salt usage found
in the rendered markdown body.
