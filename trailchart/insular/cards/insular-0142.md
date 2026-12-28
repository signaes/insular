+++
id = "insular-0142"
title = "Salt: action to reflect state in the browser URL without navigating"
state = "idle"
created = "2026-12-28T21:40:05Z"
+++

No salt action touches the browser URL: `history.replaceState` / `pushState` appear nowhere in `crates/insular/js/salt/src`, so a state that belongs in the address bar (the open product `?product=slug`, the selected tab) falls back to a custom script calling `history.replaceState`. Salt action values must also be static (`salt action values must be static` in the analyzer), so an action cannot be handed a `{{ slug }}` URL per row; it would have to read the URL from the triggering element at event time (an anchor's `href` or a `data-` attribute).

Done when: salt has an action that reflects a state change into the browser URL without navigating — replace and push modes, with the URL taken from a target element's attribute at event time (e.g. the trigger's `href`) or a static literal, respecting the static-arguments rule and existing scope targets; it updates the address bar through `history.replaceState`/`pushState`, does nothing when no URL resolves, is tree-shaken into bundles only when used, is accepted by the analyzer, and has JS tests, analyzer tests and docs in docs/salt.md.
