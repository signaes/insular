+++
id = "insular-0147"
title = "Pilot the declarative component model on a standalone bookmark/tag manager page"
state = "done"
owner = "hermes"
attempts = 1
created = "2026-12-29T18:27:11Z"
+++

Build a standalone bookmark/tag manager page (small new sample app, not tied to any existing catalog or admin editor) using the experimental component model: a tag sidebar tree with open/collapse/focus, a bookmark list, an inline edit panel with validation, and delete confirmation modal expressed as state transitions. Declare typed props and state, render purely, keep pages static HTML with fragment swaps and islands, and measure maintainability and bundle size against a handwritten script baseline.

## Done evidence

Spike 012 validated: standalone bookmark/tag manager page built from BookmarkManager.tsx with static HTML, minified island bundle, baseline metrics, transition simulation tests and browser-verified interactions (filters, edit validation, save, delete modal).
