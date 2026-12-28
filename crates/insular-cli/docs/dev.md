# Development server

`insular dev [dir] [--port <port>] [--open] [--no-serve]` builds a site,
watches its sources, and rebuilds on every change. `dir` defaults to the
current directory and `--port` defaults to `4000`.

By default `insular dev` serves the built site from `dist/` at
`http://127.0.0.1:<port>/` and pushes live-reload events over SSE. A build
error renders as an overlay in the browser while the last good page stays
visible. Pass `--open` to launch the site in the default browser.

The watcher covers `pages/`, `layouts/`, `content/`, `data/`, `components/`,
`static/`, `insular.json`, and `DESIGN.md`, and rebuilds the site when any of
them changes. Build diagnostics print the same way as `insular build`.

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
