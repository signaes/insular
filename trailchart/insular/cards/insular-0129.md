+++
id = "insular-0129"
title = "Render Insular components inside markdown content pages"
state = "done"
owner = "opencode"
attempts = 2
created = "2026-12-25T01:55:02Z"
+++

Components (custom elements such as `<card>` and `<avatar>`, with props, slots, `:if` and `<link rel="insular-import">`) can only be used from HTML pages under `pages/`. Markdown pages under `content/` are converted straight to HTML (`site/pipeline/render/markdown_page.rs`, `view_engine/content.rs`), so any component markup inside markdown has to be hand-written HTML.

adabwahisab shows the cost: its `content/dictionary/*.md` and `content/semana-1/glossary/*.md` repeat the same HTML scaffold (`entry-tabs`, `harakat-toggle`, `dictionary-sense`, `harakat-variants`) on 79 generated pages, emitted from Python (`scripts/dictionary_tabs.py`, `scripts/build_dictionary_pages.py`) — markup that a component would own once.

Scope:
- Accept Insular components inside markdown content: pick the authoring syntax (a directive/fence such as `:::name` with props and children inside fenced blocks, or raw `<component-name ...>` tags passed through), and resolve props, default/named slots and `:if` with the same rules HTML pages use.
- Run the markdown body through component expansion in both render paths (`site/pipeline/render/markdown_page.rs` and `view_engine/content.rs`) so a component in markdown behaves exactly as in an HTML page: prop checking (`insular.json` `prop_check`), `insular-import` resolution, islands, salt bindings and asset emission.
- The component scan must also discover components referenced only from markdown so their CSS/JS assets are emitted.
- Diagnostics (unknown component, invalid prop, malformed block) must report the markdown file and line in `insular check`.

Done when:
- A markdown page in `content/` can embed a component with props and children and renders the same output as the equivalent HTML page (props validated, assets emitted).
- `insular check` reports unknown components and invalid props in markdown with file:line.
- Tests: a fixture site with a markdown page using a component (props, children, an island) snapshots the rendered HTML; negative cases for an unknown component and an invalid prop produce the diagnostics.
- Documented in the docs/manual with an example. The adabwahisab markdown-component card references this one.

## Done evidence

Implemented raw HTML markdown component syntax with imports, props, slots, :if, islands, salt and asset discovery in site pipeline + ViewEngine; added markdown source-map diagnostics (unknown component/invalid prop/malformed HTML at markdown file:line), fixture snapshot test, ViewEngine/site tests and docs/manual markdown topic. Ran ./scripts/check.sh (fmt, clippy, cargo test workspace + server, doc, machete, audit, coverage 100% lines/functions, CLI builds, check --css, runtime/salt/e2e npm checks, example site check, scaffold build): passed. Commit 99753b3.
