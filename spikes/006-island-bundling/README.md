# 006: Bundle browser islands and npm imports with Rolldown/oxc

## Question

Can browser island sources (TS + npm imports) be bundled into a hashed, deterministic, tree-shaken asset with a manifest, after passing the import-boundary checker — while the served runtime stays Node/Deno-free?

## Approach

- `island/entry.ts` + `island/helpers.ts` use `clsx` (pinned 2.1.1) and expose `toggleClasses`, `focusClass`, `priceLabel`; `helpers.ts` also exports an intentionally unused string to verify tree-shaking.
- `scripts/bundle.mjs` calls Rolldown (which uses oxc internally) with `format: "iife"`, `name: "InsularIsland"`, minify, sourcemap, and a content-hash filename, writing `out/assets/insular-island-<sha16>.js`, its `.map`, and `out/manifest.json` (entry, file sizes, sha256, inputs, bundler).
- `scripts/verify.mjs` evaluates the IIFE in a Node vm sandbox: manifest/hash/filename checks, tree-shaken string absent, clsx class output, aria string, focus class, price formatting, and a < 5 KB size budget.
- The spike 003 `--check-imports` boundary checker accepts the island modules and rejects `island/bad-node.ts` (`node:fs`).
- `run.sh` bundles twice and compares the manifest hash/entry to prove byte determinism.

Run: `./run.sh`.

## Verdict: VALIDATED

- Rolldown bundles TS + npm imports into a 939-byte minified IIFE with sourcemap and hashed manifest entry; rebuilds are byte-identical.
- Unused helper export is tree-shaken; clsx class output and behavior verified by executing the bundle.
- Import boundary rejects Node built-ins before bundling.

### Notes
- Rolldown sits on oxc, so the Rust parser/transform stack is reused; the bundler runs at build time under Node/Deno only.
- Next steps for the real build: wire the manifest into Insular's asset manifest, add CSS/source-map serving conventions, and choose code-splitting/dynamic-island strategy; esbuild comparison remains optional.
