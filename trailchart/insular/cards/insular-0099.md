+++
id = "insular-0099"
title = "Publish remaining internal crates (insular-core, insular-macros)"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-21T09:07:59Z"
+++

Publish the first public alpha versions of internal crates to crates.io in dependency order: insular-core, then insular-macros (verify insular-macros dev-dependency cycle with insular). Use cargo publish --dry-run/package verification first, confirm crates.io API shows the versions, and record evidence. Requires crates.io credentials.

## Done evidence

Published insular-core 0.6.0-alpha.1 and insular-macros 0.6.0-alpha.1 to crates.io after dry-run verification; crates.io API confirms both versions (insular-macros resolves published insular-core).
