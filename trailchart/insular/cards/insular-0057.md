+++
id = "insular-0057"
title = "H2 Make CI claims honest and fix repo CI config"
state = "done"
owner = "fix-docs-ci"
attempts = 1
created = "2026-12-19T09:32:29Z"
+++

Review finding H2. .github/workflows/ci.yml is the only CI config, but the remote is GitLab (no .gitlab-ci.yml); it would also fail on GitHub because sibling path crates (../mrk-*, ../tokens-color) are never checked out and cargo-llvm-cov/llvm-tools-preview is not installed. docs/checks.md and AGENTS.md claim CI runs the gate, which is false (GEN-08).

Tasks:
- Inspect `git remote -v` and the workflow; choose the honest default: either make CI actually runnable (GitLab CI config + sibling checkout/registry strategy + llvm-cov install) or downgrade docs/card claims to "local gate only" and remove/neutralize the misleading GitHub workflow. Do not leave false claims.
- Add `"private": true` to js/e2e/package.json (research doc flags accidental publish risk).
- Fix stale docs: AGENTS.md still says "M24 planned" while PLAN says M24 done; update it. Update docs/checks.md duplicate crate versions list to match actual `cargo tree --workspace --duplicates` (six splits, not three).
- Update card insular-0010 acceptance/note if its CI claim cannot be met; do not silently rewrite history.
- Keep docs truthful (GEN-10) and check script green.
