+++
id = "insular-0147"
title = "Pilot the declarative component model on a standalone bookmark/tag manager page"
state = "idle"
created = "2026-12-29T18:27:11Z"
+++

Build a standalone bookmark/tag manager page (small new sample app, not tied to any existing catalog or admin editor) using the experimental component model: a tag sidebar tree with open/collapse/focus, a bookmark list, an inline edit panel with validation, and delete confirmation modal expressed as state transitions. Declare typed props and state, render purely, keep pages static HTML with fragment swaps and islands, and measure maintainability and bundle size against a handwritten script baseline.
