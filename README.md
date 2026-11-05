# insular

An HTML component library for Rust.

- v0.1: static-site generator over `.html` pages, layouts, and components.
- 0.2: typed Rust builders compiled from the same templates.

## Quick start

Install the CLI from this repository. The `server` feature enables the
`dev` and `preview` commands; without it you get `new`, `check`, and `build`.

```sh
# Full CLI with dev server and preview gallery
cargo install --path crates/insular-cli --features server

# Lightweight CLI without server dependencies
cargo install --path crates/insular-cli
```

Create a new site and start the dev server:

```sh
insular new my-site
cd my-site
insular dev
```

Open `http://127.0.0.1:4000` in your browser. Edit `pages/index.html` and the
page will reload automatically.

## The five commands

- `insular new <dir>` — scaffold a new site.
- `insular check [dir]` — validate a site or a tree of components.
- `insular build [dir] [--out <dir>] [--no-clean]` — build a static site.
- `insular dev [dir] [--port <port>] [--open]` — build, serve, and watch for
  changes with live reload (requires the `server` feature).
- `insular preview <components-dir> [--port <port>] [--open]` — serve a gallery
  of standalone components with optional `.preview.json` props (requires the
  `server` feature).

## Worked example

The `examples/site` directory is a complete Insular site. It uses a layout,
shared `data/nav.json`, components, and the `:each` and `:island` directives.

Build it:

```sh
insular build examples/site
```

The output lands in `examples/site/dist`:

```
dist/
├── about/
│   └── index.html
├── index.html
└── style.css
```

Key files:

- `insular.json` — site config (`site`, `out`, `layout`, `url_style`,
  `prop_check`).
- `pages/index.html` — page that imports `<card>` and loops over `users`.
- `layouts/base.html` — layout with `<slot>` for the page body and a named
  `<slot name="aside">`.
- `components/card.html` — component with default and named slots.
- `static/style.css` — copied verbatim into `dist/`.

## Repository structure

- `crates/insular-core` — `Value`, analyzer, and interpreter.
- `crates/insular` — facade and site model.
- `crates/insular-cli` — `insular` binary.

## License

MIT
