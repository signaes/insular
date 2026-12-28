+++
id = "insular-0140"
title = "Salt: exclusive toggle for single-open groups"
state = "idle"
created = "2026-12-28T21:40:05Z"
+++

Salt can toggle a class on the element nearest the trigger (`@click.prevent-default="toggle(scope('closest', '.item'), 'item--open')"`), but a binding carries a single action and `toggle` flips every matched element independently: a single-open group (accordion list, exclusive cards, menus) cannot be expressed in markup, because clicking a closed member opens it without closing the previously open one, and `remove-class` cannot be chained before the toggle to close the others. Such widgets need a custom script or island today.

Done when: salt has an exclusive toggle for a group — an action (e.g. a variant of `toggle` taking a group selector, or an `exclusive` modifier) with these rules: the trigger's own item is opened and every other member of the group is closed when the trigger's item was closed, and clicking the open member closes it; at most one member is open; it resolves its item through the existing scope mechanism (`closest`, etc.) and works with static arguments; the analyzer accepts it, the bundle tree-shakes it (only pages using it get it plus its scope helpers), the JS runtime implements it, JS tests and analyzer tests cover open, switch, close and the single-open invariant, and docs/salt.md documents it.
