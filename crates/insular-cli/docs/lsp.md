# Language Server Protocol (LSP) support

`insular` ships a language server, `insular-lsp`, that exposes the same analyzer
the build uses as IDE features. It communicates over stdio and can be used with
any editor that supports LSP.

## Starting the server

```sh
insular-lsp
# or, when installed with the lsp feature:
insular lsp
```

Install from crates.io with `cargo install insular-lsp --version 0.6.0-alpha.13`
(or `cargo install insular-cli --version 0.6.0-alpha.13 --features lsp`).

## Supported features

| Feature | What it does |
|---|---|
| Diagnostics | Analyzer errors for open `.html` templates, `.md`/`.mdx` content pages, and `.tsx` components, pages, and layouts are published on `textDocument/didOpen` and `textDocument/didChange`; invalid `insular.json` configuration is reported the same way, naming the offending key. |
| Go to definition | `Ctrl+Click` (or equivalent) on a component tag jumps to the imported `.html` file. Works in `.html` templates, in the raw HTML blocks of markdown content pages, and on imported MDX component tags. |
| Autocomplete | Inside any tag, get prop names inferred from the component definition plus all insular directives. |
| Hover | Hover over an insular directive (e.g. `:if`, `:each`, `:bridge`) to see a short description. |

## TSX components, pages, and layouts

Open `.tsx` component files are checked by the same Rust-only semantic pass as
`insular check`: module boundaries and relative imports, imported
`@insular/runtime` exports, `Props`, state values/variants and discriminant
coverage, transition return types, render component tags/child props, and
render template lowering. `.tsx` files under `pages/` expect `definePage` and
files under `layouts/` expect `defineLayout`; the same pass validates their
options, deterministic `defaults`, child component props, and lowered render
template, reporting unsupported options such as `state` or `transitions` with
`file:line:column` locations. Findings are published as `file:line:column`
diagnostics; `tsconfig.json` and `.insular/*.d.ts` remain available for editor
TypeScript support without requiring `tsc`, `npm`, or Node.js at check time.

## Markdown and MDX content files

`content/**/*.md` and `content/**/*.mdx` pages are analyzed the same way
`insular check` analyzes them: frontmatter first, then the rendered body
through the markdown pipeline or the MDX lowerer (imports, directives, slots,
and component calls). Diagnostics are reported at the original markdown or MDX
line through the source map, and go-to-definition and autocomplete work on
component tags inside raw HTML blocks and imported MDX component tags.

## Project discovery

The server walks up from the open file looking for `insular.json`. That
directory is treated as the project root: aliases declared in the config and
the site's `components/` and `content/` directories (`{{ components('...') }}`
and `{{ content('...') }}` imports, plus `@insular/components/...` and
`@insular/content/...` MDX specifiers) are used when resolving imports and
analyzing pages and markdown/MDX content files.

The server loads `insular.json` through the same validated config parser used
by `insular check` and `insular build`. A missing file leaves aliases empty
with the default `components/` and `content/` roots; malformed JSON, unknown
keys, invalid alias names, non-string alias targets, or paths outside the site
root are reported as diagnostics naming the offending key.

## Editor setup examples

### Neovim (nvim-lspconfig)

```lua
require('lspconfig').insular.setup{
  cmd = { 'insular-lsp' },
  filetypes = { 'html', 'markdown', 'mdx' },
  root_dir = require('lspconfig.util').root_pattern('insular.json'),
}
```

### VS Code

A minimal `client/src/extension.ts` can spawn `insular-lsp` for `.html`,
`.md`, `.mdx`, and `.tsx` files and forward stdio over the language client.

## Scope and limitations

- Prop hover documentation is not implemented yet.
- Rename, formatting, and code actions are not implemented.
- Diagnostics are produced by the same parser/analyzer used at build time, so
  the LSP and `insular check` should always agree.
