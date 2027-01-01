# Components in markdown and MDX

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
  helpers: `href="{{ components('card/card.html') }}"` resolves a component
  relative to the site's `components/` directory (or an alias from
  `insular.json`), and `href="{{ content('guide.md') }}"` resolves a `.md` /
  `.mdx` content document relative to the site's `content/` directory (or an
  alias), so the page can move to any depth without breaking the import. The
  content helper accepts only `.md` and `.mdx` targets and rejects paths that
  leave the content root; `as` renames the imported tag as usual. The relative
  form (`href="../components/card/card.html"`) still works but depends on where
  the markdown file sits.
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
- A component that declares only named slots and no default `<slot>` accepts
  whitespace and comments between its tags, so a raw HTML block with
  `<template slot="…">` children on their own lines passes `insular check`.
  Any other child is default-slot content and is reported as
  `` component `<name>` has no default `<slot>` ``.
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

## MDX content pages

A `.mdx` file under `content/` is a content page like `.md`, with JSX and
leading ESM component imports lowered to an Insular template before analysis.
The rendered output goes through the same layouts, props, slots, islands,
asset scan, `markdown_output` companion, and deterministic build order as a
markdown page. Selected layouts may be `layouts/<name>.html` or
`layouts/<name>.tsx` (see
[TSX pages and layouts](./components.md#tsx-pages-and-layouts)).

```mdx
---
title: Demo
count: 2
layout: base
components:
  h1: card
---

import Card from "../components/card.html";
import Counter from "../components/counter.tsx";

# {title}

<Counter label={title} count={count} />

<Card title="Featured">
  Markdown **body** inside a component slot.
</Card>

{count > 1 ? "many" : "one"}
```

### Frontmatter, props and mapping

- YAML frontmatter uses the same keys as markdown pages: `layout` selects a
  layout, `title` and other non-reserved keys become default props, and a
  sibling `<name>.json` sidecar overrides them. `components` is reserved for
  tag mapping.
- A `{identifier}` or `{props.identifier}` expression reads a prop. When the
  frontmatter defines a default for that key, the lowered expression falls
  back to it (`title ?? 'Demo'`), so an imported MDX document renders its
  frontmatter defaults when the caller omits a prop.
- `components` maps a lowercase source tag to a lowercase target tag, for
  example `h1: card` or `p: blockquote`. Targets must be standard HTML
  elements or tags imported by the file. Mapping rewrites both tags generated
  by markdown (`# Heading`, paragraphs, images) and raw HTML tags.
- `layout: null` opts out of the default layout, matching markdown pages.

### Imports

ESM imports must be leading statements and resolve to `.html`, `.svg`, `.md`,
`.mdx`, or `.tsx` files. Use a path relative to the MDX file, an
`@insular/components/...` path resolved against the site's `components/` root,
or an `@insular/content/...` path resolved against the site's `content/` root
(restricted to `.md` and `.mdx` content documents):

- `import Card from "../components/card.html";` imports an HTML (or SVG)
  component.
- `import Card from "@insular/components/card.html";` imports from the site's
  `components/` root, independent of the MDX file's directory. The prefix works
  for `.html`, `.svg`, `.tsx`, `.md`, and `.mdx` targets and nested paths such
  as `@insular/components/icons/arrow.svg`; paths that escape the components
  root are rejected with a diagnostic.
- `import Guide from "@insular/content/guide.md";` imports a `.md` or `.mdx`
  content document from the site's `content/` root, independent of the MDX
  file's directory. Nested paths such as `@insular/content/blog/post.mdx` are
  allowed, the local import name becomes the component tag, and missing
  targets, non-markdown extensions, escaping paths, or a missing content root
  are reported with located diagnostics.
- `import Counter from "../components/counter.tsx";` imports a TSX component.
  Its `Props` type is read from the component manifest at build time: missing
  required props and unknown props are diagnostics at the MDX line; `class`,
  `id`, `style`, `island`, `slot`, `key`, `data-*`, and `aria-*` are allowed
  as forwarded attributes.
- `import Guide from "./guide.mdx";` (or `.md`) imports another document as a
  component. Markdown-file components use the local import name as their tag,
  so two files with the same stem can be imported under different names.
- Named imports are supported only for `.tsx` components; type-only imports
  and `export` statements are not supported. Side-effect imports add no
  binding.

### JSX and expressions

- JSX intrinsics (`<div>`, `<br />`) and imported components (`<Card>`) follow
  normal JSX rules; fragments (`<>...</>`) lower to their children. Children
  text is rendered as inline or block markdown (headings, lists, bold, inline
  code). Void elements need no closing tag.
- Attributes accept string literals (HTML-escaped), booleans (`disabled`,
  `hidden`), numeric literals, template literals, and `{expressions}`. The
  `island` attribute lowers to Insular's `:island`; `key` is ignored.
  Spread attributes, namespaced attribute names, empty attribute expressions
  (`prop={}` or `prop={/* comment */}`), and `style={ { ... } }` objects are
  rejected with diagnostics; use classes, design tokens, or `motion` instead.
- `{expression}` in markdown body text lowers to the Insular template
  expression subset: string/number/boolean/null literals, identifiers and
  static member access, comparisons (`==`, `!=`, `<`, `<=`, `>`, `>=`),
  logical `&&`/`||`/`??`, unary `!`/`-`, ternaries, arrays, object literals,
  and template literals without interpolation. Other JavaScript (calls,
  spreads, computed keys, methods, arbitrary operators) is rejected with a
  `file:line:col` diagnostic; the JSX is not executed.
- Inside JSX children, `{condition ? <A /> : <B />}`, `{condition ? <A /> : null}`,
  and `{condition && <A />}` lower to `:if`/`:else` branches; string, boolean,
  `null`, and template-literal children render or omit deterministically.
  `{{ expression }}` passes an Insular template expression through unchanged.
- Fenced code blocks (`~~~` and backtick fences), inline code spans, HTML comments,
  `\{` / `\<` escapes, and `{/* comments */}` stay literal or are removed;
  they are not lowered as JSX or expression code.

### Escaping and diagnostics

Interpolated text and string attributes are escaped by default, matching HTML
pages. Only `:html` and `mrk::Node::Raw` bypass escaping. JSX expressions
cannot emit raw HTML.

`insular check` reports MDX errors at the source file and line: invalid
imports and unknown imported components, invalid TSX props, unsupported JSX
or expressions, malformed JSX, component mapping errors, page slot errors,
and strict `prop_check` diagnostics such as `missing prop`. Undefined prefixes
are reported against the original MDX line through the MDX source map.

## Markdown and MDX as components

`.md` and `.mdx` files can also be imported as components from HTML pages,
HTML components, layouts, markdown content, and TSX components. During site
load every markdown document outside hidden and output directories is
precompiled into an Insular template and registered in the alias table, so
the analyzer can resolve it like any other component.

- From HTML or markdown raw HTML:

  ```html
  <link rel="insular-import" href="{{ components('guide.mdx') }}" as="guide">
  <guide title="Hi"><p>Default slot child</p></guide>
  ```

  Attributes become props, default children fill `<slot>`, and named slots
  use `<template slot="name">`. A `.mdx` component's own frontmatter provides
  prop defaults and its `components` mapping; a `.md` component uses Insular
  template syntax (`{{ prop }}`, `:if`, `:each`) and its own `components`
  mapping. Imports inside the markdown component resolve relative to the
  document file. The `{{ content('...') }}` helper resolves a `.md`/`.mdx`
  content document (for example
  `<link rel="insular-import" href="{{ content('guide.md') }}" as="guide">`)
  against the site's `content/` root, independent of the importing file's
  depth.
- From TSX:

  ```tsx
  import Guide from "./guide.mdx";

  const render = ({ props }: { props: { title: string } }) => (
    <Guide title={props.title} />
  );
  ```

  A default import of a `.md`/`.mdx` file lowers into the TSX server template
  with a component import link and a tag derived from the local import name.
  Generated authoring declarations in `.insular/components.d.ts` declare
  `*.md` and `*.mdx` modules as components taking optional props, so editors
  type-check the import. TSX client child-module emission covers `.tsx` and
  `.html`/`.svg` imports; markdown imports render on the server.
- Invalid markdown components (bad frontmatter mapping, malformed MDX, an
  unknown import) are reported by `insular check` and fail `insular build`
  before any output is written. `insular test` discovers flat `*.md`/`*.mdx`
  files and `<name>/<name>.md(x)` directory components alongside HTML/TSX
  components and renders their fixtures into the same snapshot format;
  multi-root markdown components should set `"js": false` in their fixture.

## ViewEngine

`ViewEngine::render_content` runs the same markdown component expansion for
`.md` content (MDX is lowered by the static-site build). The
component imports resolve through `{{ components('...') }}`, configured
aliases, or paths relative to the content file, and the returned
`RenderMetadata` reports islands and salt usage found in the rendered markdown
body.
