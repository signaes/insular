+++
id = "insular-0195"
title = "Update mrk-css dependency to 0.3.0"
state = "done"
owner = "pi"
attempts = 1
created = "2027-01-01T02:00:26Z"
+++

mrk-css 0.3.0 (published 2026-12-31/2027-01-01) is the latest crates.io release; insular currently pins workspace mrk-css = 0.2.1 (Cargo.toml/Cargo.lock).

Scope:
- Bump workspace mrk-css dependency to 0.3.0 (Cargo.toml), refresh Cargo.lock (mrk-css 0.3.0, transitive deps unchanged: mrk ^0.11, tokens-color ^0.1.5, tokens-length ^0.2.0, color-gamut ^0.1.1).
- Fix any API changes in insular/insular-cli uses of mrk-css (CSS scoping parse_stylesheet_fallible/StyleSheet::from_items/Renderable/at_rules/rule/selector/Color::hex/CSS validation) while keeping behavior/tests unchanged.
- Verify whether mrk-style is actually used/depended on: current Cargo.toml/Cargo.lock has no mrk-style dependency, so record that mrk-style 0.1.3 needs no change here (or add/update only if a direct dependency exists).
- Update PLAN §11 decision-ledger row for the dependency bump and refresh the dependency allowlist in plan/architecture.md if stale; run full ./scripts/check.sh green.

Acceptance: Cargo.toml/Cargo.lock use mrk-css 0.3.0; all workspace tests/checks green; dependency ledger/docs updated.

## Done evidence

Update mrk-css to 0.3.0
