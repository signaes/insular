+++
id = "insular-0016"
title = "Add axe-core and HTML validation over rendered output (HTML-06 / HTML-07)"
state = "done"
owner = "html-a11y"
attempts = 1
created = "2026-12-18T17:08:44Z"
+++

HTML-06/HTML-07 require a validator and axe-core to run on rendered output, not on template source, and the browser test to check rendered output.

Current state: no axe-core or HTML validator integration exists anywhere in the repo (only mentioned in AGENTS.md and plan/authoring-format.md). The existing e2e suite is Playwright-based.

Add an automated accessibility/validity check over built example pages (site, gallery, app, backend-axum as applicable): html-validate (or equivalent) plus axe-core, wired into scripts/check.sh and CI. Fix the findings it reports (unique ids, label/for references, aria references, contrast, heading order, landmarks).

Acceptance: the check runs against rendered HTML and passes; findings are fixed or explicitly waived with a reason.

Note (2026-12-19, insular-0057/0069): the accessibility/HTML checks run in
`scripts/check.sh` via `js/e2e`'s `npm run check` locally; no CI workflow is
checked in (see insular-0010 and docs/checks.md).
