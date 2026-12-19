# npm release automation, versioning, and provenance

Date: 2026-12-18
Status: design record (research only; no CI/publish changes made)
Card: insular-0022

## Question

How should `@insular/runtime` and `@insular/salt` be versioned, gated, and
published safely from CI without long-lived npm tokens, and how are bad
releases handled?

## Evidence snapshot

- Repository origin is `git@gitlab.com:insularui/insular.git`. At the start of
  research there was no CI configuration in the tree; during research a
  concurrent uncommitted `.github/workflows/ci.yml` (GitHub Actions running
  `scripts/check.sh`) appeared. The canonical CI/repository host must be
  settled before configuring npm trusted publishing.
- Rust release tags are `v0.4.2` and `v0.4.3`; workspace version is `0.4.3`.
  `crates.io` has no `insular` crate yet.
- Both npm packages are `0.1.0`; no package has been published (registry 404
  for both names).
- `scripts/check.sh` currently runs: Rust fmt, clippy (default + server),
  tests (default + server), CLI builds, runtime `typecheck`/`test`/`check-size`,
  salt `typecheck`/`test`/`check-size`, e2e `typecheck`/`test`, and a CLI
  scaffold `new`/`check`/`build` smoke test. It does **not** run `npm ci`,
  `oxlint`, `oxfmt --check`, package build, `npm pack`, or install smoke tests.
- Local toolchain observed: Node `v26.12.1`, npm `11.20.0`. Current package
  lockfiles are v3; `js/runtime`, `js/salt`, `js/e2e` each have their own
  `package-lock.json`. The working tree has uncommitted oxlint/oxfmt additions
  from another task; do not overwrite them.
- npm trusted publishing facts (checked against npm docs on 2026-12-18):
  - Requires npm CLI >= 11.5.1 and Node >= 22.14.0.
  - Supports GitHub Actions (GitHub-hosted), GitLab.com shared runners, and
    CircleCI cloud; self-hosted runners are not supported.
  - `npm publish` / `npm stage publish` use OIDC (`id-token: write` on GitHub;
    `id_tokens` with audience `npm:registry.npmjs.org` on GitLab). Automatic
    provenance is generated for public repositories/packages on GitHub Actions
    and GitLab.com; no `NPM_TOKEN` is needed.
  - New trusted-publisher configurations (after 2026-09-03) default to
    allowing only `npm stage publish`; `npm publish` and `npm dist-tag`
    permissions must be explicitly selected.
  - `npm trust` (CLI >= 11.15.0, 2FA) requires the package to already exist on
    the registry. A new package needs one initial manual authenticated publish
    before a trusted publisher can be attached.
  - A newly created trusted-publisher configuration must complete its first
    successful publish within 2 days or it expires and must be recreated.
  - `npm dist-tag` via OIDC requires npm CLI >= 11.21.0 (or 12.2.0+); local npm
    11.20.0 is below that for dist-tag management.
  - Staged publishing (`npm stage publish` + maintainer 2FA approval) is the
    highest-assurance flow; direct publish with a protected environment/tag is
    simpler.
- JSR publishing (if ever added) supports OIDC only from GitHub Actions;
  GitLab requires a `JSR_TOKEN`. Not used in this design.

## Versioning and tagging

### Options

| Option | Pros | Cons |
|---|---|---|
| Independent semver per package, decoupled from Rust crate | Matches two-package boundary; release only changed packages; Rust-only releases don't touch npm | Two version/tag/changelog streams; compatibility table needed |
| Lockstep JS version (runtime + salt share one version) | One tag/changelog; simpler CI | Forces unnecessary bumps and couples package histories |
| Aligned to Rust crate version (`0.4.3`, tags `v*`) | One compatibility number | Rust-only releases force npm releases or drift; crate not yet on crates.io; conflates unrelated semver histories |

**Recommendation (consistent with insular-0020):** independent semver per
package, both starting at `0.1.0`, with git tags:

- `runtime-vX.Y.Z` -> publish `js/runtime` as `@insular/runtime@X.Y.Z`
- `salt-vX.Y.Z` -> publish `js/salt` as `@insular/salt@X.Y.Z`

Do not reuse the Rust `vX.Y.Z` tags for npm. Tags are append-only: never delete
or move a release tag (AGENTS.md rule). Each package has its own
`CHANGELOG.md` (Keep a Changelog) updated in a release PR/commit before
tagging. Version rules: `0.x` minor may contain breaking changes; patch is
fixes; after 1.0 standard semver. Document a compatibility table mapping
runtime/salt versions to tested `insular` crate versions; bump it when the
generated import surface or embedded dist contract changes.

Release process (manual, small-repo friendly; no extra release dependency):

1. Release PR updates `js/<pkg>/package.json` version and
   `js/<pkg>/CHANGELOG.md` (and compatibility docs if needed); full CI gate
   passes.
2. Maintainer creates annotated tag `runtime-vX.Y.Z` (or `salt-vX.Y.Z`) on the
   green commit; tag protection prevents arbitrary creation/moving.
3. Tag pipeline validates tag/version match and publishes that package only.
4. Never publish from a branch push or PR; a tag is the only publish trigger.
   If both packages change together, create two tags and publish in two
   sequential jobs (or one job that publishes both after both version checks).

## CI provider and trusted publishing

### Options

| Option | Pros | Cons |
|---|---|---|
| **GitLab CI** (`.gitlab-ci.yml`) with npm OIDC | Matches actual origin `gitlab.com/insularui/insular`; no mirror; npm supports GitLab.com OIDC + provenance; no token secret | Requires `id_tokens` config and protected GitLab environment/tags; JSR OIDC not available (not needed now) |
| **GitHub Actions** (`.github/workflows/publish.yml`) with npm OIDC | Common ecosystem, environment protection, JSR-ready later; matches the concurrent `.github/workflows/ci.yml` addition | Origin is currently GitLab; requires a canonical/mirrored GitHub repo and reconciling `repository.url` |
| Long-lived `NPM_TOKEN` | Works anywhere | Secret theft/rotation risk; unnecessary now; conflicts with provenance/trusted publishing best practice |

**Recommendation:** use OIDC trusted publishing from whichever CI/repository
host becomes canonical, with **GitHub Actions preferred if the new
`.github/workflows/ci.yml` is adopted** (it already runs `scripts/check.sh`),
and **GitLab CI OIDC if the project stays GitLab-only**. Do not split the
identity: npm validates `package.json` `repository.url` against the trusted
publisher's repository. Settle the canonical URL first (`Cargo.toml` currently
says `github.com/signaes/insular`, origin is `gitlab.com/insularui/insular`)
and make both package metadata and trusted-publisher configuration match it.
Keep the release job isolated behind one script so the host can change.

### GitLab CI shape

- Stages: `verify` (PR/branch/main + tags) -> `smoke` (build + pack + clean
  install fixture) -> `publish` (tag only, protected environment/tag,
  `needs: [verify, smoke]`).
- Use GitLab.com shared runners (trusted publishing does not support
  self-hosted runners). Node 24 LTS (>= 22.14; satisfies trusted publishing),
  install/pin npm >= 11.21.0 (or 12.2.x) so dist-tag operations work if needed.
- `verify` job:
  - install per-package deps with `npm ci` (runtime, salt, e2e) using committed
    lockfiles;
  - install Playwright browsers for e2e (`npx playwright install --with-deps
    chromium webkit` or equivalent);
  - run JS build (`npm run build`) and verify
    `git diff --exit-code -- js/runtime/dist js/salt/dist` (committed dist
    matches source);
  - run TS gate: `typecheck`, `test`, `lint` (`oxlint`), `format:check`
    (`oxfmt --check`), `check-size`;
  - run `scripts/check.sh` (which includes Rust + e2e + CLI scaffold);
  - run package smoke script (`npm pack` -> clean fixture install -> Node
    import -> TS NodeNext/bundler typecheck -> Vite/Rolldown consumer build),
    no publish.
- `publish` job (only on `runtime-v*` / `salt-v*` protected tags):
  - verify the tag matches `js/<pkg>/package.json` version and that the
    version does not already exist on npm (`npm view` is a read check; if auth
    is required, skip or use registry metadata; never publish an existing
    version);
  - re-run build + gate or consume the verified commit; build artifacts must
    be from the exact tagged commit;
  - declare GitLab OIDC:
    ```yaml
    id_tokens:
      NPM_ID_TOKEN:
        aud: "npm:registry.npmjs.org"
      SIGSTORE_ID_TOKEN:
        aud: sigstore
    ```
  - run `npm publish --access public` from `js/<pkg>` (with `prepack` running
    build + size check); do not set `NPM_TOKEN`; rely on automatic provenance
    from OIDC/public repo. Do not disable provenance with
    `NPM_CONFIG_PROVENANCE=false`.
  - protect the tag and use a GitLab protected environment with maintainer
    approval for the publish job.
- Equivalent GitHub Actions shape (if GitHub becomes canonical):
  `permissions: { contents: read, id-token: write }`, GitHub-hosted runner,
  `actions/checkout` and `actions/setup-node` pinned to commit SHAs,
  `package-manager-cache: false` for release jobs, Node 24, `npm ci`,
  `npm publish --access public`; configure trusted publisher with
  `npm trust github @insular/runtime --repo <owner>/<repo> --file publish.yml
  --env release --allow-publish --yes` (after package exists).

### Token handling and bootstrap

- No long-lived npm token in CI or repository secrets. Prefer OIDC for every
  publish. Keep 2FA enabled on maintainer accounts.
- First publish of each brand-new package cannot use trusted publishing until
  the package exists on npm (`npm trust` requires existing package). Bootstrap
  once per package:
  1. Build/smoke-test locally or in CI on the release tag; verify tarball.
  2. Maintainer with 2FA runs one interactive `npm publish --access public`
     from the clean package directory (or publishes a minimal `0.0.1`
     placeholder, then configures trust; publishing the real `0.1.0` manually
     is simpler and avoids a throwaway version). No token is stored.
  3. Immediately configure the trusted publisher:
     `npm trust gitlab @insular/runtime --project insularui/insular --file
     .gitlab-ci.yml --env release --allow-publish --yes` (and same for salt;
     use `--allow-stage-publish` too if staged flow is chosen). Add
     `--allow-publish` explicitly because new configs default to stage-only.
  4. Validate the configuration with a successful trusted publish within 2
     days (e.g., next patch/minor release), or the config expires and must be
     recreated.
  5. After trusted publishing works, set package settings to require 2FA and
     disallow tokens; revoke any temporary tokens.
- Staged publishing option: configure trusted publisher with
  `--allow-stage-publish` (and omit `--allow-publish` for stage-only), use
  `npm stage publish` in CI, and have a maintainer approve each package with
  2FA via npm CLI/web. Stronger against CI compromise but adds manual approval
  per release. Start with direct publish + protected tag/environment; enable
  stage-only later if release risk warrants it.
- If a token is ever needed for private dependencies (none currently), use a
  read-only granular token only for install; never for publish.

## Release gating checklist

Before any publish (CI and manual), require all of:

- [ ] Clean tag on `main` (or release branch) matching
      `runtime-vX.Y.Z` / `salt-vX.Y.Z`.
- [ ] `npm ci` succeeds in `js/runtime`, `js/salt`, `js/e2e` with committed
      lockfiles.
- [ ] `npm run build` succeeds and `git diff --exit-code -- js/runtime/dist
      js/salt/dist` is clean (build artifacts committed/reproducible).
- [ ] `npm run typecheck`, `npm test`, `npm run check-size` pass in both
      packages.
- [ ] TS gate: `oxlint` and `oxfmt --check` pass (and are wired into
      `scripts/check.sh` or the CI verify job).
- [ ] `scripts/check.sh` passes end-to-end (Rust fmt/clippy/tests/builds, JS
      runtime/salt, Playwright e2e, CLI scaffold smoke).
- [ ] `npm pack --json` contents match the allowlist; LICENSE/README/CHANGELOG
      present; no `src/`, `tests/`, `scripts/`, or runtime deps.
- [ ] Clean-fixture install smoke passes: Node import, TS `NodeNext` and
      `bundler` typecheck, Vite/Rolldown consumer build, optional Playwright
      browser load.
- [ ] Version in `package.json` matches the tag and is not already published;
      changelog entry exists.
- [ ] Publish job has OIDC permission, protected tag/environment approval, no
      `NPM_TOKEN`, provenance enabled/automatic, and publishes only the tagged
      package with `--access public`.
- [ ] Post-publish check: `npm view @insular/<pkg>@X.Y.Z version dist.tarball`
      and verify provenance attestation/registry metadata; install from
      registry in a fresh temp dir and re-run import smoke if feasible.

### PR dry-run policy

- On pull requests and main branch: run build, TS gate, `scripts/check.sh`,
  `npm pack --dry-run --json` (assert file list/exports), and clean-fixture
  install from local tarballs. No publish, no OIDC `id-token` permission
  needed, no registry credentials.
- On release tags: run the same gate plus `npm publish --dry-run` (optional
  preflight in the OIDC-enabled job) before the real `npm publish`; never use
  `--dry-run` as a substitute for the smoke test.
- `npm publish --dry-run` / `npm pack` must never run on untrusted fork
  pipelines with write credentials; keep publish job tag/protected-only.

## Lockfile and exact-pin policy (TS-08)

- Commit each package's `package-lock.json` (v3) and use `npm ci` everywhere in
  CI; do not use floating `npm install`.
- Pin exact versions for tools that affect build/publish output:
  `vite`, `rolldown` (if direct), `typescript`, `oxc-transform`, `vitest`,
  `oxlint`, `oxfmt`; currently several are `^` ranges. Update to exact pins in
  the implementation card and commit the resulting lockfiles. `@types/node`
  may be pinned exact too for reproducibility.
- Add `"packageManager": "npm@<exact>"` (and/or `engines`) to package
  metadata; CI installs/uses that pinned npm version (>=11.21.0 for OIDC
  dist-tag support, >=11.15.0 for `npm trust`). Keep Node version pinned in CI
  (e.g., Node 24 LTS, satisfying >=22.14.0).
- Do not add a release framework dependency (changesets, semantic-release)
  without a decision-log entry; manual version/changelog in a release PR is
  sufficient for two packages and avoids another supply-chain surface.
- If a dependency/action is added, pin exact/SHA and justify in the commit;
  release jobs must not use dependency caches (`package-manager-cache: false`
  on GitHub Actions) to avoid stale/cached artifacts.

## Rollback, deprecation, and failure handling

- npm versions are immutable: never overwrite a published version. Never use
  `npm unpublish` as rollback; it is policy-restricted and breaks consumers.
- Bad release:
  1. Stop further publishes; document the affected versions.
  2. Publish a fixed patch/minor as the new `latest` (same trusted pipeline).
  3. Run `npm deprecate @insular/<pkg>@X.Y.Z "<reason and replacement>"` as a
     maintainer with 2FA (deprecate is interactive; OIDC does not support it)
     so installs warn without breaking lockfiles.
  4. If a prerelease was published, ensure `latest` still points to the last
     good stable version (dist-tag management requires OIDC `dist-tag`
     permission and npm >=11.21.0, or maintainer local 2FA). Do not move
     release git tags; append a fix release tag instead.
  5. If credentials are suspected compromised: trusted publishing means there
     is no long-lived token to revoke, but revoke/rotate any maintainer tokens
     and trusted-publisher configs, require 2FA, and publish a fixed patch.
- Pre-release channel: publish prereleases with `--tag next` (or
  `npm publish --tag next --access public`) and keep `latest` stable-only.
  Document that `next` is unsupported/pre-release.
- Failed CI publish before upload: fix and rerun from the same tag/commit; if
  upload partially succeeded, check `npm view` before retrying (never try to
  republish the same version).

## Acceptance criteria for follow-up implementation cards

- [ ] CI pipeline exists (GitLab CI primary, or GitHub Actions if repo moves)
      with verify/smoke/publish separation; publish only on protected
      `runtime-v*` / `salt-v*` tags with maintainer approval.
- [ ] PR/main pipeline runs `npm ci`, build, `git diff --exit-code -- dist`,
      TS gate (typecheck/test/lint/format), `scripts/check.sh`, `npm pack
      --dry-run`/clean-install smoke, with no publish credentials/OIDC.
- [ ] Release job uses OIDC trusted publishing, no `NPM_TOKEN`, automatic
      provenance, pinned Node/npm, and publishes only the tagged package with
      `--access public`.
- [ ] Trusted publisher configs are documented for both packages, including
      bootstrap manual publish and 2-day validation window.
- [ ] Lockfiles committed, build tools exact-pinned, `npm ci` used; CI Node/npm
      versions pinned and documented.
- [ ] Changelog/version/tag procedure documented and verified by a dry run;
      rollback/deprecation procedure documented.
- [ ] Nothing is published to npm as part of the CI implementation card until
      the maintainer explicitly performs the bootstrap/first release.

## Concrete next steps

1. Decide canonical repository/CI host and fix repository URLs in package and
   Cargo metadata.
2. Add `.gitlab-ci.yml` (or `.github/workflows/publish.yml`) with verify and
   smoke jobs first; run on PR/main without secrets.
3. Update `scripts/check.sh` (or CI verify) to include `npm ci`, build,
   `git diff --exit-code`, oxlint, oxfmt check, and package smoke test.
4. Implement package build/metadata from insular-0021; pin tool versions.
5. Bootstrap first publish manually with 2FA, attach trusted publishers via
   `npm trust`, and validate with the next release within 2 days.
