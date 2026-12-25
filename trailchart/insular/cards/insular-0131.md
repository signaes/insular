+++
id = "insular-0131"
title = "Resolve insular-import through a build-time path helper, like static()"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-25T16:42:38Z"
+++

Following insular-0129, a markdown content page imports a component with a relative path:

```markdown
<link rel="insular-import" href="../components/card/card.html">
```

That relative href is fragile: it depends on the page's directory depth (a page moved one level deeper breaks it), on the component's location, and it silently becomes literal HTML when it stops resolving — exactly the problem `{{ static('style.css') }}` solved for assets. Components should be referenced the same way static files are: a path expression resolved at build/analyse time.

Scope:
- Let `<link rel="insular-import">` take a build-time path expression that resolves a component by its logical path under the site's `components/` root (and configured aliases), mirroring `{{ static('...') }}` — for example `<link rel="insular-import" href="{{ components('card/card.html') }}">` (or `components('card')` if the directory/stem form is preferred — pick one rule, document it). The resolution must not depend on the importing file's location.
- The helper is not a markdown-only feature: it must work **everywhere a `<link rel="insular-import">` is read today** — inside markdown content under `content/`, inside HTML pages under `pages/`, inside layouts, and **inside a component template importing another component** (the same `register_import` path, recursive). It must resolve the same way in the build, `insular check`, the ViewEngine content/page paths and the LSP diagnostics.
- Configured aliases work both as a bare `href="alias-name"` (today's form) and inside the helper (`components('alias-name')`).
- Unknown component path: report a diagnostic at the importing file and line (markdown line for content, template line for HTML pages) naming the path, instead of leaving `<link>` literal — in `insular check` and the build.
- Keep the existing relative `href="…/components/x.html"` form working for compatibility, but document the expression form as the recommended one in `crates/insular-cli/docs/markdown.md` (and the HTML-pages/ViewEngine docs).

Done when:
- A component import via the helper resolves from a page at any depth and from an alias; moving the page does not break it.
- A missing component path via the helper is a `insular check` diagnostic at the right file:line and fails the build.
- Markdown body, HTML page, layout, component-to-component import, `insular check`, ViewEngine and LSP share the resolution; docs updated (`docs/markdown.md`, the HTML-pages/ViewEngine docs); tests cover helper import from markdown, from an HTML page, from inside a component, via an alias, and the missing path; `./scripts/check.sh` passes.

## Done evidence

Commit 28e698a: <link rel="insular-import" href="{{ components('card/card.html') }}"> resolves at analysis time via Aliases::resolve_component — an alias name wins, else the path joins the site's components root (config load sets components_root = <root>/components, included in the default config when insular.json is missing; LSP loader and insular-email builtins set it too). parse_import_href accepts only components('one-string-literal'); other expressions, malformed expressions, paths with .. / leading slash / backslash and unknown components produce diagnostics (unknown component `path`, invalid component path, must be components('path')). Works for markdown content at any depth, HTML pages, layouts and component-to-component imports, in build, check, ViewEngine and LSP; relative href and bare alias keep working. Docs updated (markdown.md, components.md import table, view-engine.md, patterns.md). Tests: core helper_import (10) + site part_21 (5). ./scripts/check.sh passed (fmt, clippy, tests, doc, machete, audit, coverage 100%/100%, CLI builds, CSS, npm + e2e).
