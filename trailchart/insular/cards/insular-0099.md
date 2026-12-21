+++
id = "insular-0099"
title = "Publish remaining internal crates (insular-core, insular-macros)"
state = "idle"
created = "2026-12-21T09:07:59Z"
+++

Publish the first public alpha versions of internal crates to crates.io in dependency order: insular-core, then insular-macros (verify insular-macros dev-dependency cycle with insular). Use cargo publish --dry-run/package verification first, confirm crates.io API shows the versions, and record evidence. Requires crates.io credentials.
