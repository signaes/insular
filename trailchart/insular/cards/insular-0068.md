+++
id = "insular-0068"
title = "L5 Fix gallery escaping gaps"
state = "done"
owner = "fix-cli"
attempts = 1
created = "2026-12-19T09:32:30Z"
+++

Review low finding L5 (gallery escaping, pre-existing but carried through HTML work):
- crates/insular-cli/src/gallery/variant.rs:30 and util.rs:34-40 emit single-quoted `data-insular-props='{props_json}'` without escaping `'`; a quote in props breaks out of the attribute. Use proper HTML escaping for single-quoted attributes (or double-quoted with escaping) and add tests.
- crates/insular-cli/src/gallery/handlers.rs:64-68 and preview.rs:33,91,119 interpolate path stems into hrefs unescaped; HTML/URL-escape them and add tests.
Keep gallery/a11y/e2e tests green; verify cargo fmt/clippy/test workspace green.
