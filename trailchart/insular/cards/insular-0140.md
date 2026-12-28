+++
id = "insular-0140"
title = "Salt: exclusive toggle for single-open groups"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-28T21:40:05Z"
+++

Salt can toggle a class on the element nearest the trigger (`@click.prevent-default="toggle(scope('closest', '.item'), 'item--open')"`), but a binding carries a single action and `toggle` flips every matched element independently: a single-open group (accordion list, exclusive cards, menus) cannot be expressed in markup, because clicking a closed member opens it without closing the previously open one, and `remove-class` cannot be chained before the toggle to close the others. Such widgets need a custom script or island today.

Done when: salt has an exclusive toggle for a group — an action (e.g. a variant of `toggle` taking a group selector, or an `exclusive` modifier) with these rules: the trigger's own item is opened and every other member of the group is closed when the trigger's item was closed, and clicking the open member closes it; at most one member is open; it resolves its item through the existing scope mechanism (`closest`, etc.) and works with static arguments; the analyzer accepts it, the bundle tree-shakes it (only pages using it get it plus its scope helpers), the JS runtime implements it, JS tests and analyzer tests cover open, switch, close and the single-open invariant, and docs/salt.md documents it.

## Done evidence

Implemented toggle-exclusive(group, target, className) across analyzer, tree-shaken bundle, mount registry, JS runtime, tests and docs (commit fd50ce0). Commands: (1) cd crates/insular/js/salt && npm run check -> tsc, oxlint, oxfmt --check OK; vitest 11 files / 533 tests passed; check-size 27415 bytes raw, 12788 bytes gzipped OK (budgets 28672/13312). (2) cargo test -p insular-core salt_toggle_exclusive -> 4 passed; cargo test -p insular salt_assets -> 25 passed. (3) bash /Users/thiagooliveira/.hermes/cache/scratch/gate-insular.sh -> fmt, clippy (workspace + server), cargo test workspace, cargo doc, machete, audit, coverage (TOTAL functions 2030/2030 100%, lines 19926/19926 100%), builds, insular check --css, runtime/salt npm checks all passed; e2e had 107 passed, 30 skipped, 1 failed: backend-axum a11y could not bind 127.0.0.1:3000 because unrelated studio_sh (PID 75234) already listens there (environment port conflict, unrelated to card). Remaining post-e2e steps run manually: insular check examples/site -> No problems found; fresh insular new/check/build -> Built 1 page(s), 1 asset(s), 0 island(s).
