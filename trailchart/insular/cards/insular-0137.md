+++
id = "insular-0137"
title = "Expose render metadata and salt bundle helpers without the site feature"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-28T21:40:01Z"
+++

A rendering host that renders Insular templates itself through `insular_core` (its own expression functions for `static()` / `csrf_token()`) and depends on `insular` with `default-features = false` (no `site` feature) cannot produce the client runtime that rendered nodes ask for:

- `view_engine::metadata_from_nodes` is `pub(super)`, so no public call returns a `RenderMetadata` / `SaltUsage` for rendered `mrk::Node`s (or for rendered HTML). `SaltUsage` and its public fields exist, but the scan of `data-insular-salt-*` actions, modifiers, scopes, `data-insular-bridge-link` / `-form` and `-stream` lives only in the private `runtime` module.
- the salt helpers (`runtime::salt_assets::{collect_usage, collect_usage_from_nodes, bundle_name, inject_salt_script}`) live in that same private `runtime` module, re-exported only through `insular::site::salt_assets` under the `site` feature. `ViewEngine::salt_bundle(&usage)` is public, but nothing public derives a `SaltUsage` from nodes, names the bundle (`salt-<hash>.js`) or injects the script tag into a node tree.

A framework serving live pages therefore cannot ship the salt runtime the build would emit (pages carrying `@click` / `:bridge` attributes stay inert).

Done when: without the `site` feature the crate exposes documented public API to (a) compute `RenderMetadata` / `SaltUsage` from `&[mrk::Node]` and from rendered HTML, (b) return the tree-shaken bundle and its deterministic file name for a usage, and (c) inject the `<script type="module" src="...">` tag before the end of a `mrk::Node` tree's body; `ViewEngine`'s render-with-metadata path and the static build call the same implementation (no second scanner); `RenderMetadata::merge` unions every field (it currently drops `bridge_links` and `bridge_stream`); unit tests cover usage collected from nodes for actions, modifiers, scopes, bridge links and bridge stream, bundle name determinism, merging a bag with bridge fields, and empty usage (empty bundle, no tag); docs describe the API for rendering hosts.

## Done evidence

cargo check -p insular --no-default-features: Finished dev profile; cargo test -p insular --lib: 463 passed; focused part_04 6 passed, metadata 4 passed, merge 1 passed; bash gate-insular.sh passed fmt, clippy (workspace + server), cargo test workspace/server, cargo doc, cargo machete, cargo audit, coverage 100% lines (19967) and functions (2034), builds, CSS check, JS runtime/salt checks; e2e 107 passed with 1 failure in backend-axum a11y because port 3000 is occupied by unrelated studio_sh process (environment); remaining example-site check, new scaffold check/build, and insular check examples/site: No problems found / Built 1 page
