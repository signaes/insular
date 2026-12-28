+++
id = "insular-0135"
title = "Add --no-serve to insular dev for frameworks that serve their own app"
state = "idle"
created = "2026-12-28T18:38:41Z"
+++

`insular dev` always starts an HTTP server on `--port` (default 4000) with SSE reload. A framework that renders Insular views at runtime and serves its own app (Peninsular, main-0043) only needs the build-and-watch half: rebuilding `dist` when a view, component, layout, stylesheet or `DESIGN.md` changes, without binding a port.

Done when: `insular dev --no-serve` (flag name fixed, Peninsular spawns exactly this) runs the initial build, watches and rebuilds on change, binds no port and starts no HTTP server, exits cleanly on Ctrl-C, and reports build errors the same way; without the flag the existing serve behaviour is unchanged; CLI parse and the watch-only run path are tested (no port bind in the test), and the coverage gate still passes; `insular dev --help`, the man page/chapter and README mention the flag.
