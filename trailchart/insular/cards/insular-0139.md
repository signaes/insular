+++
id = "insular-0139"
title = "Runtime component discovery recognises the TypeScript sibling"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-28T21:40:01Z"
+++

`runtime::components::discover::entry_for` fills `ComponentEntry.js_path` only when `<name>.js` exists next to `<name>.html` (`let js_path = parent.join(format!("{name}.js")); js_path.is_file()`). A component whose behaviour is in a TypeScript sibling (`<name>.ts`) — the form the build compiles, preferring `.ts` over `.js` through `component_assets`'s sibling detection and `island_assets::island_sibling_assets` — is therefore reported as having no script by the runtime component registry, and `ViewEngine::component_assets(tag)` returns `js: None` for it while the static build hashes and links its compiled script.

Done when: component discovery recognises the TypeScript sibling the same way the build does (`<name>.ts` wins over `<name>.js`; the registry states which script source was found instead of leaving the caller to guess), `ViewEngine::component_assets(tag)` returns that script path for a TS-only component and its docs say the path is the script source the build compiles (not compiled JavaScript), existing `.js` sibling behaviour is unchanged, tests cover flat and directory components with `.ts`, with `.js`, with both (`.ts` preferred) and with neither, and the docs describe it.

## Done evidence

cargo check -p insular --no-default-features: Finished dev. gate-insular.sh: fmt, clippy (workspace + server), tests (462 insular, 308+6 cli, etc.), doc, machete, audit, coverage (100.00% lines/functions), builds, check --css (21 stylesheets), runtime and salt npm checks all passed; js/e2e failed only because port 3000 was already occupied by another process (backend-axum bind blocked; test hit the existing listener). Manually ran insular check examples/site (No problems found) and new/check/build scaffold (Built 1 page(s), 1 asset(s), 0 island(s)).
