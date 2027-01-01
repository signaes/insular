+++
id = "insular-0106"
title = "Migrate insular-cli from ureq 2 to ureq 3"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-21T09:19:20Z"
+++

Track the deferred dependency-duplication fix: insular-cli uses ureq 2.12.1 which pulls webpki-roots 0.26 and 1.0.11. Migrate the HTTP/component-fetch code and tests to ureq 3.x, update Cargo.lock/PLAN/docs/checks duplicate list, and run the full gate. Verify no webpki-roots duplicate remains.

## Done evidence

- Bumped workspace `ureq` requirement from `2.10` to `3`; `Cargo.lock` resolves `ureq` 3.6.1 with `ureq-proto` 0.7.3, `base64` 0.23.1, `aws-lc-rs` 1.20.0 / `aws-lc-sys` 0.48.0 (default `rustls` provider), and `webpki-roots` 1.0.11. `cargo tree --workspace --duplicates` confirms no `webpki-roots` duplicate remains.
- Updated `crates/insular-cli/src/add/fetch.rs` for ureq 3: `response.into_body().into_reader()` for limited response reads and `ureq::Error::StatusCode(404)` for optional root files; size cap and error messages unchanged. Existing HTTP/component-fetch tests in `crates/insular-cli/src/add/tests/coverage.rs` are protocol-level raw TCP fixtures and pass unchanged against ureq 3 (all 45 `add::` tests passed).
- Updated `crates/insular-cli/docs/checks.md` duplicate-version review: removed the resolved `webpki-roots` split, added the new `base64` 0.22.1 (`oxc_transformer` 0.96.0) vs 0.23.1 (`ureq` 3.6.1 / `ureq-proto` 0.7.3) split, and refreshed the audit date. Appended PLAN.md §11 decision 218.
- Full repository gate passed serialized under `/tmp/insular-gate.lock`: `./scripts/check.sh` exit 0, coverage 100% lines/functions, cargo audit no vulnerabilities (same three unmaintained warnings), JS runtime 682 tests, salt 693 tests, Playwright 121 passed / 31 skipped, example/site and scaffold checks passed.

## Done evidence

Migrated insular-cli component fetch to ureq 3.6.1; webpki-roots duplicate removed; docs/PLAN updated; full gate green
