+++
id = "insular-0150"
title = "Allow npm imports in TSX components with build-time vs browser-island boundaries"
state = "done"
owner = "hermes"
attempts = 1
created = "2026-12-29T20:45:28Z"
+++

Specify how component modules import npm packages: resolution happens under the build-time JS runtime (node_modules, lockfile, Deno npm: imports), build-only imports never ship to the browser, and imports used by client transitions must be browser-safe. Add lint/check rules for Node built-ins or side-effectful imports in island modules and document the environment split.

## Done evidence

Spike 005 validated: clsx resolved and rendered identically under Node and Deno, tsrs/oxlint accept it, import checker rejects node builtins and side-effect imports.
