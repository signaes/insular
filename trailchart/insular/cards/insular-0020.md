+++
id = "insular-0020"
title = "Research npm/JSR publishing strategy for @insular/runtime and @insular/salt"
state = "done"
owner = "npm-research"
attempts = 1
created = "2026-12-18T17:08:44Z"
+++

Goal: decide how the TypeScript/JavaScript packages in js/runtime and js/salt should be published for external consumers.

Research and weigh:
- Registry: public npm, JSR, GitHub Packages, or a combination; scope ownership and availability of `@insular/*` names.
- Package boundaries: one package or separate `@insular/runtime` and `@insular/salt`; how they depend on each other and on the Rust-side generated artifacts.
- Target consumers: browser ESM imports, bundlers, SSR/Node, Playwright/e2e fixtures; what a consumer must install and import.
- Licensing, README/docs, changelog and support policy.
- Relationship to the Rust crate release cadence and version numbers.

Deliverable: a decision record (e.g. research/typescript-publishing.md or docs/) with options weighed, a recommendation, and concrete acceptance criteria for implementation cards. Do not publish anything yet.
