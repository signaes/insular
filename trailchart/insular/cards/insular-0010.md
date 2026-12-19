+++
id = "insular-0010"
title = "Align scripts/check.sh with the AGENTS.md gate and run it in CI (RUST-09 / GEN-08)"
state = "done"
owner = "ts-gate"
attempts = 1
created = "2026-12-18T17:00:38Z"
+++

RUST-09 requires one check script the same as CI.

AGENTS.md lists `cargo doc --workspace --no-deps`, `cargo machete` and `insular check examples/site`; scripts/check.sh omits them and the repository has no CI configuration.

Add the missing checks (or document why the script differs), add a CI job that runs scripts/check.sh, and record the command output in the card reason.

Acceptance: a clean checkout passes the same commands locally and in CI.

Note (2026-12-19, insular-0057): the CI half of this acceptance cannot be met in
this tree. The remote is GitLab and there is no `.gitlab-ci.yml`; a clean
checkout cannot build because `mrk`, `mrk-html`, `mrk-components`, and
`mrk-css` are unpublished sibling path crates (`../mrk*`) used from
`[workspace.dependencies]` and `[patch.crates-io]`. The misleading uncommitted
`.github/workflows/ci.yml` was removed and `docs/checks.md` now describes
`scripts/check.sh` as a local gate only. The missing local checks were added to
`scripts/check.sh` and run locally; CI remains unmet until the sibling crates
are published and a CI host is configured (RUST-09).
