+++
id = "insular-0151"
title = "Bundle browser islands and their npm imports with Rolldown/oxc"
state = "done"
owner = "hermes"
attempts = 1
created = "2026-12-29T20:45:28Z"
+++

Evaluate bundling island JS (salt actions, local transition runtime, imported npm packages) into hashed assets wired through the insular asset manifest. Compare Rolldown and oxc/esbuild paths for tree-shaking, source maps, deterministic output and size budgets; keep served runtime Node-free.

## Done evidence

Spike 006 validated: Rolldown bundles TS + clsx into 939-byte deterministic hashed IIFE with map/manifest, tree-shaking/size/smoke checks pass, import boundary rejects node builtin.
