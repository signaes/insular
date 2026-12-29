# 004: Build-time JS runtime adapter (Node default, Deno supported)

## Question

Can the build-time component evaluator be runtime-agnostic — one compiled ESM component plus one `h()` serializer, executed by a pluggable Node or Deno runner — so the host picks/auto-detects the runtime, pinned versions are recorded, and the same component produces byte-identical cells everywhere?

## Contract

- `scripts/h.mjs`: shared `h()` -> HTML serializer + `normalizeCore`.
- `scripts/runner.mjs`: pure ESM, Node- and Deno-compatible. Reads a job JSON, installs `h` on `globalThis`, imports the lowered component module, renders every fixture x state cell, checks transition closure and the initial->toggle render, and prints one JSON result on stdout including runtime name/version.
- `jobs/status-row.json`: component module/export, fixtures, state variants, reference snapshot directory, toggle transition.
- `scripts/adapter.mjs`: host-side adapter that runs under Node or Deno (uses `Deno.Command` with `--allow-run --allow-read --allow-write --allow-env --allow-sys` when hosted by Deno, `node:child_process` under Node; results record `adapter.host`). Discovers available runtimes (`node`, `~/.deno/bin/deno`, `$DENO_BIN`, `deno`), selects via `--runtime auto|node|deno|both` or `INSULAR_JS_RUNTIME`, spawns the runner per runtime (`deno run --allow-read --allow-write`), writes `out/result-<runtime>.json` and `out/cells-<runtime>/*.html`, checks every cell against spike-001 snapshots, and when both runtimes run compares cells/toggle/metadata byte-for-byte.

Run: `./run.sh` (or `node scripts/adapter.mjs --runtime deno --job jobs/status-row.json --out out`).

## Verdict: VALIDATED

```
PASS [node v26.12.1] rendered 4 cells
PASS [deno 2.9.8] rendered 4 cells
PASS node and deno produced byte-identical cells, toggle output and metadata
PASS explicit runtime selection (node) wrote only the node result
PASS Deno adapter host ran both runtimes, diffed byte-identical cells and recorded host metadata
PASS Deno adapter host explicit --runtime deno selected only deno
PASS Deno adapter host auto prefers node
PASS Deno adapter host honours INSULAR_JS_RUNTIME=deno
PASS env runtime selection (INSULAR_JS_RUNTIME=deno) chose deno
```

### Notes / limits
- The adapter host runs under both Node (`node:child_process`) and Deno (`Deno.Command`); `run.sh` executes it under both and verifies the results. The runner and serializer are runtime-agnostic ESM.
- Runtime versions are recorded in each result JSON; pin them in CI/build manifests when golden snapshots must be stable across machines.
- Node/Deno are build-time only; the served Insular/Peninsular runtime remains Rust + precompiled browser JS.
