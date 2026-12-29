+++
id = "insular-0146"
title = "Generate static HTML for the full props x state matrix of each component"
state = "idle"
created = "2026-12-29T18:27:11Z"
+++

For every component, generate a static HTML page for each reachable props and state combination so states are renderable without JS. Use this matrix for golden snapshots, accessibility checks, visual regression and design review. Model state as a bounded sum type so impossible combinations do not exist, keep data fixtures separate from state, and record which transitions connect states.
