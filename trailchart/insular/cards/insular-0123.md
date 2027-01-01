+++
id = "insular-0123"
title = "Inject the home directory into output validation"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-24T15:43:02Z"
+++

GEN-04, GEN-18. crates/insular/src/site/build/output.rs:47: validate_out calls std::env::var_os("HOME") during build preparation to reject out == home, an environment lookup inside the computation. Conforming: read the home directory once at the CLI edge and pass it into Site/BuildOptions (or a small Environment struct), so validate_out is pure and testable with an explicit home path. Verify with unit tests passing an explicit home value and asserting the home/root/git guards; run cargo test -p insular --features site.

## Done evidence

Home dir injected via BuildOptions/DevOptions; validate_out pure; tests, docs, full gate green

## Implementation evidence

- **Library**: `crates/insular/src/site/build/output.rs` `validate_out(root, out, home)` now takes an explicit `Option<&Path>` and performs no environment lookup; `BuildOptions.home` (`site/build/options.rs`) is threaded through `prepare_build`. `DevOptions.home` (`dev/mod.rs`) is threaded through `dev/build.rs` and `dev/watch.rs` so the watch loop's initial and rebuild paths validate against the injected home.
- **CLI edge**: new `crates/insular-cli/src/environment.rs` reads `HOME` once per command (`home_dir()`); `build_cmd`, `dev`, and `health` read it at the edge and pass it into `BuildOptions`/`DevOptions`/`check_health`. `None` disables only the home-directory guard.
- **Tests**: `site::build::tests::part_17` passes explicit home values and asserts outside-root, site-root, `.git`, home, and canonicalize-root guards plus a full dry-run build rejecting `out == home`; `dev::tests` covers injected home in `build_site`; `health::tests` covers injected-home build readiness failure and `None` success; `environment.rs` tests `home_dir()`. Existing tests updated for the new fields/arguments.
- **Docs**: `plan/rust-api.md` documents `BuildOptions.dry_run` and `.home`; `plan/cli.md` §7.8 records CLI reads `HOME` once and library purity; `README.md` build snippet uses `Default`; `crates/insular-cli/docs/dev.md` documents `DevOptions.home`.
- **Gate**: `./scripts/check.sh` serialized under `/tmp/insular-gate.lock` exit 0; coverage TOTAL regions 53217 (351 missed, 99.34%), functions 3110/0 missed 100.00%, lines 33908/0 missed 100.00%; fmt/clippy/docs/machete/audit/JS/E2E/example/scaffold checks green.
