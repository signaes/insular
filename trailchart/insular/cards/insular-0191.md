+++
id = "insular-0191"
title = "Support @insular/content scoped imports in MDX and {{ content() }} import helper for HTML"
state = "done"
owner = "opencode"
attempts = 1
created = "2027-01-01T01:03:03Z"
+++

Follow-up to insular-0189 (@insular/components/ scoped MDX imports).

Scope to evaluate and implement:
- MDX import declarations accept @insular/content/<path> resolved against the site's content/ root independent of the MDX file location, restricted to markdown/MDX content documents (.md/.mdx) — e.g. import Something from "@insular/content/something.md"; nested paths under content/ allowed.
- HTML import href helper {{ content('path.md') }} (mirroring {{ components('...') }}) for <link rel="insular-import" href="{{ content('...') }}"> in HTML pages/layouts/components/markdown raw HTML, resolving against the site content root; keep it an import helper (not a general expression function) unless a separate case needs eval support.
- Store content_root alongside components_root in Aliases (configured at Site load/config, LSP load_aliases, precompile/test-runner paths); allow safe-path validation, as= tag renames, precompiled markdown/MDX aliases, and located diagnostics for missing targets, unsupported extensions, traversal/absolute/invalid paths, and missing content root.
- Preserve existing relative imports, @insular/components imports, and bare package rejection.
- Update crates/insular-cli/docs/markdown.md import rules/examples and README; add unit/error matrix, site build, test-runner and LSP coverage.

Acceptance: tests/docs updated, ./scripts/check.sh green; durable decision row added if API shape settles.

## Done evidence

- Implementation: `Aliases` now stores `content_root` alongside `components_root` with `with_content_root`, `content_root()`, and alias-or-content-root `resolve_content`. Site config load, `Site::load` precompile, LSP `load_aliases`, test runner, and TSX pipeline configure both roots and precompile site content documents.
- MDX: `@insular/content/<path>` specifiers resolve `.md`/`.mdx` documents under the site `content/` root independent of MDX depth, allow nested paths and `as`/local-name tag mapping, lower to `{{ content('...') }}`, preserve relative/`@insular/components/` imports and bare-package rejection, and report located diagnostics for missing targets, unsupported extensions, unsafe/absolute/traversal paths, and missing content root (also fixed the stored component-path diagnostic text).
- HTML helper: `{{ content('path.md') }}` works only as an import href helper in pages, layouts, components, and markdown raw HTML, resolves against the content root or an alias, supports `as=`, requires precompiled markdown/MDX aliases, and rejects non-markdown targets and unsafe paths.
- Tests: core import helper matrix (nested paths, aliases, `as`, missing/unprecompiled targets, bad paths/extensions, malformed expressions, missing root); MDX scoped content success/error matrix with locations; runtime markdown raw HTML; site build covering page/layout/component/markdown/MDX plus error diagnostics; TSX content-root pipeline; test runner scoped content imports; LSP diagnostics/load_aliases and content helper resolution; config content-root assertions.
- Docs/plan: updated `crates/insular-cli/docs/markdown.md`, `README.md`, `components.md`, `lsp.md`, `plan/contract.md` §9.26, and `PLAN.md` §11 decision row 211.
- Gate: `./scripts/check.sh` exit 0 under `/tmp/insular-gate.lock` (fmt, clippy, workspace/server tests, docs, machete, audit, llvm-cov 100% lines/functions, builds, CSS check, runtime/salt/e2e JS checks, example check, fresh-site scaffold check/build). No new dependencies.
