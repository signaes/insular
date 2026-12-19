+++
id = "insular-0018"
title = "Move component colors/spacing to OKLCH tokens and verify contrast (CSS-01 / CSS-03)"
state = "done"
owner = "css-tokens"
attempts = 1
created = "2026-12-18T17:08:44Z"
+++

CSS-01/CSS-03 require tokens rather than raw hex or magic pixels, color authored in OKLCH, and verified contrast (4.5:1 body text, 3:1 large text/interface edges).

Evidence: 19 CSS files contain raw hex values, including component CSS outside themes: examples/gallery/components/validated-form/validated-form.css, examples/gallery/components/shadcn/*/*.css, examples/backend-axum/components/*.css, examples/gallery/themes/default.css and dark.css. No OKLCH is used anywhere.

Define the color/spacing tokens once (OKLCH), switch component CSS to `var(--...)`, and add contrast checks for text/edges. Keep dark mode as a token swap.

Acceptance: no raw hex or magic spacing remains in component CSS outside token definitions; contrast checks pass.
