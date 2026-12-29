# 011: Static props x state matrix generator (card 0146)

## Question

Can we generate a standalone static HTML page for every fixture x state variant of each TSX component from the real component render path, with a gallery, golden hashes, basic accessibility checks and transition links between cells — identically under Node and Deno?

## Approach

- Consumes the spike 010 component manifest (`out/components.json`) and lowered component ESM (`out/<component>.js`) plus fixture presets (`fixtures/<component>.json`).
- For each component: renders every fixture preset x every `state.variants` entry via the component's real `render({ props, state })` and the shared `h()` serializer (no hand-written fixture HTML), writing a standalone document `matrix/<component>/<fixture>__<state>.html` (`lang="pt-BR"`, inline styles, `data-component`/`data-fixture`/`data-state`).
- Basic a11y checks per cell: buttons have accessible text or `aria-label`, images have `alt`, no positive `tabindex`.
- Simulates every transition from every state x fixture: records outcome (`state` or `bridge`), and links to the target cell when the resulting state matches a declared variant (e.g. `reset` -> idle cell); off-matrix states (e.g. increment count 1 not in representative variants) are recorded explicitly with `to: null`.
- Emits `matrix.json` (cells with sha256 + state/fixture metadata, transitions, counts) and `index.html` gallery linking every cell.
- `run.sh` generates twice under Node (byte-identical manifest check) and once under Deno, verifying cell hashes and gallery are identical across runtimes, then runs `verify-matrix.mjs` assertions.

Run: `./run.sh` (needs the lowerer/tsrs setup from spikes 003/009; `TSRS_BIN` optional for manifest build).

## Verdict: VALIDATED

```
node: PASS matrix has both components
node: PASS counter-card cells cover fixtures x variants
node: PASS counter-card cell files exist
node: PASS idle cell rendered real content
node: PASS reset transition links to the idle cell
node: PASS off-matrix increment state recorded explicitly
node: PASS price-tag has one state x two fixtures
node: PASS gallery links every cell
node: PASS all cells report a11y ok
PASS Node matrix generation is byte-deterministic
PASS Deno matrix generation produces identical cell hashes
PASS gallery is byte-identical across Node and Deno
PASS matrix generator spike complete
```

### Limits / next
- Fixture presets are authored JSON; richer presets (long/error/empty) can be added per component.
- Variants cover representative states per kind; transitions yielding states outside `variants` are recorded but not generated as cells (follow-up: auto-add reachable transition states or constrain transitions to bounded variants).
- A11y checks are basic static assertions; full axe/visual regression checks can run on the generated gallery in CI.
- Component assets currently use inline styles; wiring CSS/base path and golden screenshots remains for the real build integration and pilot (card 0147).
