+++
id = "insular-0120"
title = "Escape build errors in the dev overlay"
state = "idle"
created = "2026-12-24T15:43:02Z"
+++

HTML-05. crates/insular-cli/src/dev/handlers.rs:71: the overlay script concatenates the build error string html directly into overlay.innerHTML. Build errors include user-controlled template text (unknown tags, expressions, paths), so a malformed template can inject HTML/script into the dev page. Conforming: build the overlay with DOM nodes and set the error text with textContent, or escape &, <, >, quotes before innerHTML; only an explicitly named raw path may bypass escaping. Verify with a dev handler test asserting a build error containing <img onerror=...> is rendered as text; run cargo test -p insular-cli --features server.
