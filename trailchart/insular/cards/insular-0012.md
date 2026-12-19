+++
id = "insular-0012"
title = "Sweep GEN-16 blank lines before blocks and GEN-17 named conditions"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-18T17:00:38Z"
+++

GEN-16: open a new paragraph for a block — blank line before an if, match, loop or nested function, so the setup reads on its own.
GEN-17: a long or compound condition becomes its own function named after the condition it tests.

Sweep non-test code crate by crate, extracting named predicate functions where conditions are long or compound. Keep behaviour unchanged; scripts/check.sh must stay green.

Acceptance: style sweep is complete with no behaviour changes.
