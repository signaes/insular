+++
id = "insular-0156"
title = "Integrate the TSX compiler core into the Insular site module"
state = "done"
owner = "hermes"
attempts = 1
created = "2026-12-29T21:44:21Z"
+++

Add a production site::tsx module behind the site feature implementing the spike 003 TSX-to-JS lowering core: parse TSX with workspace oxc, strip types, lower JSX to classic h() calls, emit ESM, rewrite relative imports (.js for extensionless, .js appended to .html imports), return typed errors, and expose public API from insular::site::tsx. Unit tests must cover static/typed TSX, import rewriting, and parse/transform errors. Follow-up cards cover CLI wiring, import/purity/lint gates, types sidecar integration and manifest/matrix generation.

## Done evidence

Phase 1 integrated: site::tsx::lower_tsx with typed errors, import rewriting and 6 unit tests; no-default-features check passes.
