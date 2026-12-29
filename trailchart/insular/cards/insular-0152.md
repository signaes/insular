+++
id = "insular-0152"
title = "Enforce deterministic pure component evaluation at build time"
state = "idle"
created = "2026-12-29T20:45:28Z"
+++

Guard matrix/SSR evaluation against clock, locale, randomness and environment reads: pass those values as props or fixtures, disallow side-effectful module imports, and fail snapshot checks when output is unstable. Implement as oxc AST visitor / oxlint rules and a determinism test in the matrix harness.
