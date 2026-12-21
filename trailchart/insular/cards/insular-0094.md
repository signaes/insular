+++
id = "insular-0094"
title = "Review and update all documentation"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-21T09:07:59Z"
+++

Review README.md, docs/README.md, architecture, build-pipeline, components, design-system, distribution, email, islands, lsp, patterns, salt, view-engine, checks, and PLAN references for accuracy against current code (design-md 0.2.0, crate-local JS assets under crates/insular/js, mrk-css 0.2.1, crates.io resolution, release status, commands, MSRV). Fix stale paths, outdated dependency notes, and broken examples. Run doc/check commands.

## Done evidence

Reviewed docs: fixed broken duplicate-crate bullet in docs/checks.md, added insular-email to architecture crate map and clarified insular-core dependency invariant, updated README LSP feature description, noted design-md 0.2.0 in design-system docs, and clarified insular-email distribution status. cargo doc --workspace --no-deps passes.
