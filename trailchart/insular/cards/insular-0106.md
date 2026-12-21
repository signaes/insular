+++
id = "insular-0106"
title = "Migrate insular-cli from ureq 2 to ureq 3"
state = "idle"
created = "2026-12-21T09:19:20Z"
+++

Track the deferred dependency-duplication fix: insular-cli uses ureq 2.12.1 which pulls webpki-roots 0.26 and 1.0.11. Migrate the HTTP/component-fetch code and tests to ureq 3.x, update Cargo.lock/PLAN/docs/checks duplicate list, and run the full gate. Verify no webpki-roots duplicate remains.
