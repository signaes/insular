+++
id = "insular-0096"
title = "Review and fix remaining dependency duplication"
state = "idle"
created = "2026-12-21T09:07:59Z"
+++

Inspect cargo tree --workspace --duplicates after mrk-css 0.2.1. Document or fix any remaining splits (bitflags, hashbrown, miniz_oxide, syn, etc.) where practical; update docs/checks.md and PLAN decisions. Do not force incompatible upstream pins just to silence duplicates; record blockers.
