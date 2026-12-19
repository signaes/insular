+++
id = "insular-0028"
title = "Wire scripts/check-css.mjs into scripts/check.sh and CI (CSS-01 / CSS-03)"
state = "done"
owner = "html-a11y"
attempts = 1
created = "2026-12-18T17:34:46Z"
+++

Follow-up from insular-0018: `scripts/check-css.mjs` is a standalone static checker (validated against 21 stylesheets and contrast in light/dark) but is not wired into the repository gate.

Add `node scripts/check-css.mjs` to scripts/check.sh so CI runs it, and confirm it passes with the current CSS.

Acceptance: scripts/check.sh and the CI workflow run the CSS token/contrast checker.

Note (2026-12-19, insular-0057/0069): `node scripts/check-css.mjs` runs in
`scripts/check.sh`, but no CI workflow is checked in; the misleading uncommitted
`.github/workflows/ci.yml` was removed. The CI half of the acceptance is unmet
until a CI host is configured (see insular-0010 and docs/checks.md).
