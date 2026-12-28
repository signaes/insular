+++
id = "insular-0138"
title = "Expose component client-asset planning for a template without the site feature"
state = "idle"
created = "2026-12-28T21:40:01Z"
+++

The client-asset planning that the static build uses to link component CSS and TS/JS siblings per page (`runtime::component_assets::{collect_component_defs, regular_asset_stems, sibling_assets, asset_stem}`, plus the logical URL convention `/components/<stem>.js|css`) lives in the private `runtime` module and is only re-exported through the `site` feature (`insular::site::component_assets`). A runtime rendering host that depends on `insular` with `default-features = false` (no `site`) can render templates via `insular_core` and has the parsed `Template`, but cannot ask insular which components a template uses nor which of them ship sibling CSS/TS/JS assets, and would have to reimplement the conditional/walk over component defs, slots, and nested components. It also cannot map a component to its asset logical URL (`/components/<stem>.js`) the way the build does.

Done when: without the `site` feature the `insular` crate exposes public API that, for a parsed page/template (and layout), returns the component asset stems/requirements used by it — the same result the static build computes (regular components only, `.ts` sibling preferred over `.js`, CSS and JS separately, nested components and slot content included) — and the logical component asset URL convention is documented next to it; the static build uses the same implementation; unit tests cover a page with nested components and slots, `.ts` vs `.js` siblings, components without assets; docs describe it for runtime hosts.
