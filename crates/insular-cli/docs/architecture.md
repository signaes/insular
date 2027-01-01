# Architecture overview

`insular` is organized as a Rust workspace with a small TypeScript client
runtime. This page shows the high-level relationships.

## Crate map

```mermaid
flowchart TB
    subgraph Workspace
        cli[insular-cli<br/>commands & dev server]
        lib[insular<br/>Site + ViewEngine + dev watch]
        core[insular-core<br/>parser / analyzer / renderer]
        macros[insular-macros<br/>components! macro]
        email[insular-email<br/>email-safe rendering]
        lsp[insular-lsp<br/>language server]
    end

    cli --> lib
    cli --> lsp
    cli -. email feature .-> email
    lib --> core
    macros --> core
    email --> lib
    email --> core
    lsp --> lib

    core --> mrk[mrk / mrk-parse-html<br/>markup data model]
```

## Static-site data flow

```mermaid
flowchart LR
    pages[pages/*.html<br/>pages/*.tsx<br/>pages/*.json]
    layouts[layouts/*.html<br/>layouts/*.tsx]
    components[components/**/*<br/>.html .svg .tsx .md .mdx]
    data[data/*.json]
    static[static/*]
    content[content/**/*.md<br/>content/**/*.mdx]

    subgraph Build
        index[index templates]
        analyze[lower TSX/MDX<br/>analyze imports &<br/>component tags]
        render[render pages]
        assets[hash & copy assets]
        salt[tree-shake salt bundle]
        islands[emit island runtime<br/>+ generated view modules]
        motion[emit motion bundle<br/>+ per-page motion CSS]
    end

    pages --> index
    layouts --> index
    components --> index
    data --> index
    content --> index

    index --> analyze
    analyze --> render
    render --> assets
    render --> salt
    render --> islands
    render --> motion

    assets --> dist[dist/]
    salt --> dist
    islands --> dist
    motion --> dist
    render --> dist
    static --> assets
```

## Backend rendering flow

```mermaid
sequenceDiagram
    participant Browser
    participant Axum as Rust backend (axum)
    participant VE as ViewEngine
    participant Core as insular-core

    Browser->>Axum: GET /about
    Axum->>VE: render_page("about", props, layout)
    VE->>Core: parse + analyze + render
    Core-->>VE: HTML string + RenderMetadata
    VE-->>Axum: HTML
    Axum-->>Browser: 200 OK + HTML

    Browser->>Axum: GET /about<br/>X-Insular-Component: true
    Axum->>VE: render("card", props)
    VE->>Core: render component only
    Core-->>VE: fragment HTML
    VE-->>Axum: fragment
    Axum-->>Browser: 200 OK + fragment
```

## Key invariants

1. **Output is escaped by default.** Only `:html` and `mrk::Node::Raw` produce
   raw output.
2. **`insular-core` has no third-party dependencies.** It owns the parser,
   analyzer, expression evaluator, and renderer; its only dependencies are the
   first-party `mrk` and `mrk-parse-html` crates.
3. **Component tags resolve only from explicit imports.** An unknown tag is
   literal HTML.
4. **Builds are reproducible.** The same inputs produce byte-identical output
   in sorted traversal order.
5. **A build writes only inside `out`.** Cleaning `out` is guarded by safety
   checks.
