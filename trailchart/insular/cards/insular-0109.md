+++
id = "insular-0109"
title = "Track post-alpha dependency upgrades (oxc_*, tower-lsp, notify)"
state = "idle"
created = "2026-12-21T09:19:20Z"
+++

Revisit the remaining duplicate/outdated dependency families after alpha: pinned oxc_* 0.96.0 vs current, tower-lsp 0.20/lsp-types 0.94 vs newer releases, notify 7 vs 9, and serde_yaml deprecation. Evaluate upgrades with full test/coverage/e2e gate and document decisions.
