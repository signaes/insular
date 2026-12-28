+++
id = "insular-0139"
title = "Runtime component discovery recognises the TypeScript sibling"
state = "idle"
created = "2026-12-28T21:40:01Z"
+++

`runtime::components::discover::entry_for` fills `ComponentEntry.js_path` only when `<name>.js` exists next to `<name>.html` (`let js_path = parent.join(format!("{name}.js")); js_path.is_file()`). A component whose behaviour is in a TypeScript sibling (`<name>.ts`) — the form the build compiles, preferring `.ts` over `.js` through `component_assets`'s sibling detection and `island_assets::island_sibling_assets` — is therefore reported as having no script by the runtime component registry, and `ViewEngine::component_assets(tag)` returns `js: None` for it while the static build hashes and links its compiled script.

Done when: component discovery recognises the TypeScript sibling the same way the build does (`<name>.ts` wins over `<name>.js`; the registry states which file was found instead of leaving the caller to guess), `ViewEngine::component_assets(tag)` returns a script path for a TS-only component, and the runtime can obtain the JavaScript for it (transpiled through the same TypeScript seam the build uses, exposed without requiring the `site` feature); existing `.js` sibling behaviour is unchanged; tests cover flat and directory components with `.ts`, with `.js`, with both (`.ts` preferred) and with neither; docs describe it.
