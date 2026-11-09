# Components

Components in insular are plain `.html` files. Their file stem becomes the tag
name: `components/card.html` is used as `<card>`. You can also group a component
and its assets in a directory.

## Flat and directory components

```
components/
├── card.html              # flat component
└── card/                  # directory component
    ├── card.html
    ├── card.css
    ├── card.js            # or card.ts, compiled to JS at build time
    ├── card.preview.json
    └── tests/
        ├── default.test.json
        └── default.snapshot.html
```

Flat files take precedence if both exist. Directory components are the default
shape produced by `insular component generate`.

## Co-located assets

A directory component can ship CSS, JavaScript or TypeScript, preview variants,
and snapshot fixtures next to its template:

| File | Purpose |
|---|---|
| `card.css` | Styles linked when the component is used on a page. |
| `card.js` / `card.ts` | Behavior for the component or its island runtime. |
| `card.preview.json` | Props for the gallery preview page. |
| `tests/*.test.json` | Snapshot-test fixtures. |
| `tests/*.snapshot.html` | Committed rendering snapshots. |

TypeScript siblings are transpiled to JavaScript at build time. If both `.js`
and `.ts` exist, `.ts` wins and a warning is printed.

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

## When to scope

- Use **global** scope when components are purely token-driven (recommended for
  most design-system work).
- Use **local** scope when a component needs concrete selectors that should not
  affect sibling components, or when you are vendoring third-party components
  whose styles you want to isolate.

Local scoping is opt-in so token-driven components keep the smallest possible
output and the simplest debugging experience.
