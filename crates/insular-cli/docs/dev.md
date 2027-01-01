# Development server

`insular dev [dir] [--port <port>] [--open] [--no-serve]` builds a site,
watches its sources, and rebuilds on every change. `dir` defaults to the
current directory and `--port` defaults to `4000`.

By default `insular dev` serves the built site from `dist/` at
`http://127.0.0.1:<port>/` and pushes live-reload events over SSE. A build
error renders as an overlay in the browser while the last good page stays
visible; the overlay listens for the `build-error` SSE event, so a dropped or
reconnecting SSE connection does not look like a build failure, and a later
successful rebuild sends `clear` to remove the overlay. The error text is
written with DOM `textContent`, so template source or paths in a diagnostic
appear literally instead of being interpreted as HTML. Pass `--open` to launch
the site in the default browser.

The watcher covers `pages/`, `layouts/`, `content/`, `data/`, `components/`,
`static/`, `insular.json`, and `DESIGN.md`, and rebuilds the site when any of
them changes. Changes under `dist/` and editor swap files (`.swp`, `.swx`,
`.swo`, `~`, `.#…`, `#…#`, `.DS_Store`) are ignored. Build diagnostics print
the same way as `insular build`.

If the filesystem watcher cannot be created, or a watched path cannot be
registered (for example because of permissions or a path race), `insular dev`
prints an error naming the path and exits non-zero instead of serving without
live reload. `insular gallery` behaves the same way when its components
directory cannot be watched. The embeddable API returns these failures as
`DevError::Watcher`.

## Watch without serving

`--no-serve` runs only the build-and-watch half: it performs the initial build,
keeps watching for changes and rebuilding `dist/`, and never binds a port or
starts the HTTP server. `--port` and `--open` have no effect in this mode. This
is for frameworks that render Insular views at runtime and serve their own
application; point them at the site root and let them consume `dist/`.

```sh
insular dev --no-serve my-site
```

Ctrl-C (SIGINT) stops the watch loop.

## Embedding the watch loop

The same build-and-watch loop is a library API in the `insular` crate behind
the `watch` feature (enabled by `site`, and by the default features):

```rust
use std::path::Path;
use insular::dev::{BuildEvent, DevError, DevOptions};

async fn watch_site(root: &Path) -> Result<(), DevError> {
    let mut watch = insular::dev::watch(root, DevOptions::default()).await?;
    println!("built {} page(s)", watch.initial_report().pages);

    while let Some(event) = watch.recv().await {
        match event {
            BuildEvent::Built(report) => println!("rebuilt {}", report.pages),
            BuildEvent::Failed(failure) => eprintln!("{failure}"),
        }
    }

    Ok(())
}
```

`insular::dev::watch(root, options)` performs the initial build before it
returns. The returned `DevWatch` carries the initial `BuildReport`, yields
`BuildEvent::Built(BuildReport)` or `BuildEvent::Failed(BuildFailure)` for each
rebuild, and never opens a port, serves HTTP, or prints to stdout. Watched
paths, ignore rules, and the debounce window live in the library, so the CLI
and embedders share one definition. `DevOptions::home` carries the home
directory into output validation; the CLI reads `HOME` once, and embedders
leave it `None` or supply their own path so the library never reads the
environment during a build. `DevWatch::shutdown().await` stops the
watcher and waits for its task; dropping the handle stops it as well. The
`watch` feature lives next to `site`, so enabling either brings the loop in.
