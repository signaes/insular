+++
id = "insular-0135"
title = "Add --no-serve to insular dev for frameworks that serve their own app"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-28T18:38:41Z"
+++

`insular dev` always starts an HTTP server on `--port` (default 4000) with SSE reload. A framework that renders Insular views at runtime and serves its own app (Peninsular, main-0043) only needs the build-and-watch half: rebuilding `dist` when a view, component, layout, stylesheet or `DESIGN.md` changes, without binding a port.

Done when: `insular dev --no-serve` (flag name fixed, Peninsular spawns exactly this) runs the initial build, watches and rebuilds on change, binds no port and starts no HTTP server, exits cleanly on Ctrl-C, and reports build errors the same way; without the flag the existing serve behaviour is unchanged; CLI parse and the watch-only run path are tested (no port bind in the test), and the coverage gate still passes; `insular dev --help`, the man page/chapter and README mention the flag.

## Done evidence

Implemented insular dev --no-serve; cargo test -p insular-cli --features server --bins: 309 passed (incl. 2 CLI parse tests and no-serve watch-only/no-bind test); cargo fmt --check + clippy (workspace and --features server) clean; cargo doc, machete, audit clean; scripts/coverage.sh: 100.00% lines and 100.00% functions; insular check --css passed 21 stylesheets; JS runtime and salt npm checks passed; e2e 107 passed/1 failed because 127.0.0.1:3000 is occupied by an unrelated local studio_sh process (backend-axum page received foreign HTML, no lang/title); remaining smoke steps (examples/site check, new/check/build) passed; manual --no-serve run built, rebuilt on change, bound no port, and exited on SIGINT.
