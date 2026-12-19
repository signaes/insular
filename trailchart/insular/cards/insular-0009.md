+++
id = "insular-0009"
title = "Add cargo audit and dependency hygiene to the check script (RUST-13)"
state = "done"
owner = "ts-gate"
attempts = 1
created = "2026-12-18T17:00:38Z"
+++

RUST-13: dependencies are supply chain — run cargo audit on a cadence, use `cargo tree --duplicates` to collapse versions, and remove feature flags nothing uses.

scripts/check.sh runs neither cargo audit nor cargo tree --duplicates, and there is no CI configuration to run them on a cadence.

Add the audit check (or a documented cadence), record duplicate crate versions to collapse, and remove unused feature flags. Silence an advisory only with a written reason.

Acceptance: the audit is part of the documented gate or cadence and the duplicate tree is recorded or collapsed.

Note (2026-12-19, insular-0057/0069): `scripts/check.sh` now runs
`cargo audit`, and `docs/checks.md` records the six duplicate version splits
from `cargo tree --workspace --duplicates`. No CI configuration is checked in,
so both checks run only on the local gate (see insular-0010 and docs/checks.md).
