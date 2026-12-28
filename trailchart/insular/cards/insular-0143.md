+++
id = "insular-0143"
title = "Insular-bridge links update the browser URL after a swap"
state = "idle"
created = "2026-12-28T21:40:05Z"
+++

A `:bridge` link swaps page content without a reload, but the browser URL is left untouched: `bridge-links.ts` calls `preventDefault`, fetches the link's `href` with `X-Insular-Bridge: 1`, swaps the target and never calls `history.pushState`/`replaceState` (`history` appears nowhere in `crates/insular/js/salt/src`). A bridged link that addresses a state (`?product=slug`, a tab, a page of a list) therefore leaves the address bar showing the old URL, so a reload loses the state and the link cannot be shared.

Done when: a bridge link (and a bridge form whose request URL is known) can declare its history behaviour in the bridge config — push, replace, or none, with the link default being push — the URL is updated to the requested URL only after a successful swap (a failed request leaves the URL as it was), `popstate` (back/forward) re-requests the URL now in the address bar with the bridge header and swaps the configured target without pushing again, targets that disappeared are handled without throwing, the runtime stays out of bundles that do not use bridge links, JS tests and analyzer tests cover push, replace, none, failure and back/forward, and docs/salt.md documents it.
