+++
id = "insular-0141"
title = "Salt: action to set or toggle an attribute (aria-expanded)"
state = "idle"
created = "2026-12-28T21:40:05Z"
+++

Salt actions change classes (`toggle`, `add-class`, `remove-class`) or the `hidden` attribute (`show`, `hide`); no action sets or toggles another attribute, so a disclosure row cannot keep `aria-expanded` in sync with its open class from markup (measured: the action list in `insular-core`'s salt analyzer and `crates/insular/js/salt/src/actions/` has no attribute action, and there is no aria handling anywhere in the salt runtime). Accessible disclosure widgets therefore need a custom script just to write `aria-expanded`.

Done when: salt can set/toggle an attribute on its target from a binding — a `set-attr`-style action (target, attribute name, and either a literal value or a toggled pair such as `"true"`/`"false"`) with scope targets supported and static arguments respected; the analyzer accepts it, the bundle tree-shakes it, the JS runtime implements it, JS tests and analyzer tests cover set, remove and toggle (including `aria-expanded`), and docs/salt.md documents it.
