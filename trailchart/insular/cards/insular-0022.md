+++
id = "insular-0022"
title = "Research npm release automation, versioning and provenance"
state = "done"
owner = "npm-research"
attempts = 1
created = "2026-12-18T17:08:44Z"
+++

Goal: design a safe release process for publishing the TypeScript packages.

Research and weigh:
- Versioning: independent semver per package vs aligned with the insular Rust crate versions; how tags and changelogs are produced.
- CI publishing: npm trusted publishing/provenance (`npm publish --provenance`), token handling, dry-run (`npm pack`/`npm publish --dry-run`) on pull requests.
- Release gating: `scripts/check.sh` + TS gate + package smoke tests before publish; who can publish and how rollback/deprecation works.
- Lockfile and exact-pin policy (TS-08) for publishing tools.

Deliverable: a release workflow design and a concrete checklist, plus implementation cards for CI changes. Do not publish anything yet.
