+++
id = "insular-0026"
title = "Refresh site_dist fixture after CSS token changes and verify full check"
state = "done"
owner = "html-a11y"
attempts = 1
created = "2026-12-18T17:29:50Z"
+++

After insular-0018/0019 CSS changes, `examples_site_builds_to_expected_tree` fails because examples/site/static/style.css changed the generated hash (built `style.a700a2ad4e3ab851.css` vs fixture `style.ab7efce8303223ad.css`).

Regenerate/update the site_dist fixture to match the new CSS output, then run `cargo test --workspace` and the full `scripts/check.sh` to confirm the tree is green.

Acceptance: full check script passes end-to-end.
