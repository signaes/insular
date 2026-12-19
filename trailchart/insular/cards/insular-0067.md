+++
id = "insular-0067"
title = "L4b Restore or document removed email public API methods"
state = "done"
owner = "fix-macros"
attempts = 1
created = "2026-12-19T09:32:30Z"
+++

Review low finding: dead published methods removed without changelog (`BuiltinDir::path`, `EmailTemplate::builtins_path`) during insular-0006/0003 work.

Decide and implement: restore `EmailTemplate::builtins_path` (public API) with a test/usage so it is not dead, and either restore `BuiltinDir::path` if needed or document the internal removal; record the API change in PLAN §11 or changelog as appropriate. Keep clippy/fmt/tests green.
