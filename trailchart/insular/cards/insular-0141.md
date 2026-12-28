+++
id = "insular-0141"
title = "Salt: action to set or toggle an attribute (aria-expanded)"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-28T21:40:05Z"
+++

Salt actions change classes (`toggle`, `add-class`, `remove-class`) or the `hidden` attribute (`show`, `hide`); no action sets or toggles another attribute, so a disclosure row cannot keep `aria-expanded` in sync with its open class from markup (measured: the action list in `insular-core`'s salt analyzer and `crates/insular/js/salt/src/actions/` has no attribute action, and there is no aria handling anywhere in the salt runtime). Accessible disclosure widgets therefore need a custom script just to write `aria-expanded`.

Done when: salt can set/toggle an attribute on its target from a binding — a `set-attr`-style action (target, attribute name, and either a literal value or a toggled pair such as `"true"`/`"false"`) with scope targets supported and static arguments respected; the analyzer accepts it, the bundle tree-shakes it, the JS runtime implements it, JS tests and analyzer tests cover set, remove and toggle (including `aria-expanded`), and docs/salt.md documents it.

## Done evidence

Implemented set-attr(target, name, value, off?) across analyzer, bundle, mount registry, JS runtime, tests and docs (commit 28fc181). Commands: (1) cd crates/insular/js/salt && npm run check -> tsc, oxlint, oxfmt --check OK; vitest 12 files / 554 tests passed; check-size 28883 bytes raw, 13397 bytes gzipped OK (budgets 29696/14336). (2) cargo test -p insular-core salt_set_attr -> 4 passed; cargo test -p insular --lib salt_assets -> 33 passed. (3) bash /Users/thiagooliveira/.hermes/cache/scratch/gate-insular.sh -> fmt, clippy (workspace + server), cargo test workspace, cargo doc, machete, audit, coverage (TOTAL functions 2042/2042 100%, lines 20012/20012 100%), builds, insular check --css, runtime/salt npm checks all passed; e2e had 107 passed, 30 skipped, 1 failed: backend-axum a11y fetched unrelated studio_sh on 127.0.0.1:3000 (environment port conflict, unrelated to card). Post-e2e steps run manually: insular check examples/site -> No problems found; fresh insular new/check/build -> No problems found, Built 1 page(s), 1 asset(s), 0 island(s).
