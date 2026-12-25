+++
id = "insular-0131"
title = "Resolve insular-import through a build-time path helper, like static()"
state = "idle"
created = "2026-12-25T16:42:38Z"
+++

Following insular-0129, a markdown content page imports a component with a relative path:

```markdown
<link rel="insular-import" href="../components/card/card.html">
```

That relative href is fragile: it depends on the page's directory depth (a page moved one level deeper breaks it), on the component's location, and it silently becomes literal HTML when it stops resolving — exactly the problem `{{ static('style.css') }}` solved for assets. Components should be referenced the same way static files are: a path expression resolved at build/analyse time.

Scope:
- Let `<link rel="insular-import">` take a build-time path expression that resolves a component by its logical path under the site's `components/` root (and configured aliases), mirroring `{{ static('...') }}` — for example `<link rel="insular-import" href="{{ components('card/card.html') }}">` (or `components('card')` if the directory/stem form is preferred — pick one rule, document it). The resolution must not depend on the importing file's location.
- Resolve the expression in the same places the import is read today: the site pipeline (markdown body and HTML pages), `insular check`, and the ViewEngine content path; support aliases.
- Unknown component path: report a diagnostic at the importing file and line (markdown line for content, template line for HTML pages) naming the path, instead of leaving `<link>` literal — in `insular check` and the build.
- Keep the existing relative `href="…/components/x.html"` form working for compatibility, but document the expression form as the recommended one in `crates/insular-cli/docs/markdown.md` (and the HTML-pages/ViewEngine docs).

Done when:
- A component import via the helper resolves from a page at any depth and from an alias; moving the page does not break it.
- A missing component path via the helper is a `insular check` diagnostic at the right file:line and fails the build.
- Markdown body, HTML page, `insular check` and ViewEngine share the resolution; docs updated; tests cover helper import, alias, and missing path; `./scripts/check.sh` passes.
