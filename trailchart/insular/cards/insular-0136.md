+++
id = "insular-0136"
title = "Expose the dev watch and build loop as an insular library API"
state = "idle"
created = "2026-12-28T18:46:14Z"
+++

`insular dev` owns the build-and-watch loop (crates/insular-cli/src/dev/{mod.rs,build.rs,watch.rs}) and only exposes it through the CLI binary. A framework or tool that wants rebuilds in-process has to spawn `insular dev --no-serve` as a child and infer rebuilds by watching `dist/assets.json` (Peninsular, main-0043/main-0044), which needs the `insular` binary installed next to the app, cannot share the event stream with the caller's own dev server (live reload), and duplicates what the CLI already knows.

Done when: the `insular` crate (behind the existing `site` feature) exposes the watch/build loop as a library API -- e.g. `insular::dev::watch(root, options)` returning an async stream of build outcomes (built report / failed diagnostics) that the caller polls or awaits, cancel-safe (dropping the stream or a shutdown handle stops the watcher and its tasks) with no server or port involved; the CLI's `dev` and `dev --no-serve` (insular-0135) become thin wrappers over that API with identical behaviour and messages; watcher ignore rules (dist itself, editor swap files) live in one place in the library; tests cover: change detection decision as a pure function, a temp fixture site rebuilds when a view file changes, the stream yields the build report and then the error on a broken template, cancellation stops the watcher (no task leaks); 100% coverage gate still passes; docs (docs / man chapter, crate docs) describe the API for embedders next to the CLI usage.
