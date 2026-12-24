+++
id = "insular-0123"
title = "Inject the home directory into output validation"
state = "idle"
created = "2026-12-24T15:43:02Z"
+++

GEN-04, GEN-18. crates/insular/src/site/build/output.rs:47: validate_out calls std::env::var_os("HOME") during build preparation to reject out == home, an environment lookup inside the computation. Conforming: read the home directory once at the CLI edge and pass it into Site/BuildOptions (or a small Environment struct), so validate_out is pure and testable with an explicit home path. Verify with unit tests passing an explicit home value and asserting the home/root/git guards; run cargo test -p insular --features site.
