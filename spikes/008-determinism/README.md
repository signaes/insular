# 008: Deterministic, pure component evaluation

## Question

Can build-time evaluation reject components that depend on clock, randomness, locale or environment reads, and fail golden snapshot checks when rendered output drifts?

## Approach

- `spike-oxc-lower --check-purity <files>` parses TSX/TS with oxc_ast_visit and rejects:
  - `Math.random`, `Date.now`, `performance.now`, `new Date()` without explicit timestamp,
  - `process.env`/`Deno.env`, `Intl`, `navigator`, `window`, `document`, `performance`, `crypto` globals,
  - `crypto.randomUUID`/`getRandomValues`, `fetch`, `setTimeout`, `setInterval`,
  - locale-dependent `toLocaleString`/`toLocaleDateString`/`toLocaleTimeString`/`localeCompare`.
  Diagnostics tell the author to pass formatted/time values as props or fixtures.
- `components/price-tag.tsx` is deterministic (props: label, amountCents, formattedWhen).
- `scripts/render.mjs` is runtime-agnostic; `run.sh` renders the lowered component twice under Node and twice under Deno, then `scripts/stability.mjs` compares all four snapshots byte-for-byte.
- A tampered snapshot copy is fed to `stability.mjs` to prove the check fails on drift.

Run: `./run.sh`.

## Verdict: VALIDATED

```
PASS purity checker accepts the deterministic component
PASS purity checker rejects NoisyDate (non-deterministic access `Date.now` ...)
PASS purity checker rejects NoisyRandom (non-deterministic access `Math.random` ...)
PASS purity checker rejects NoisyLocale (locale-dependent `toLocaleString` ...)
PASS purity checker rejects NoisyEnv (non-deterministic access `process.env` ...)
PASS repeated Node/Deno renders are byte-identical
PASS stability check fails on a drifted snapshot
PASS determinism spike complete
```

### Limits
- Static purity checks are syntax-level (AST); dynamic imports or data read through imported npm packages need the runtime snapshot check to catch drift.
- Timezone/locale behavior also depends on the build host environment; CI should pin `TZ`/locale as well as runtime versions.
- Side-effectful imports remain enforced separately by `--check-imports` (card 0150).
