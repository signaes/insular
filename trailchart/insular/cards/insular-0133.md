+++
id = "insular-0133"
title = "Ignore whitespace-only default slot content when validating a component with only named slots"
state = "done"
owner = "pi"
attempts = 1
created = "2026-12-26T00:24:08Z"
+++

A component that declares only named slots and no default `<slot>` (e.g. `<entry-tabs>` in adabwahisab, which has `<slot name="lisan">` and friends) fails `insular check` when invoked as a raw HTML block:

```
error: content/p.md:5:1: component `<entry-tabs>` has no default `<slot>`
```

The newline and indentation between the opening tag and the `<template slot="…">` children become a whitespace-only text node in the call's default slot, and `has_unmatched_default_slot` (`crates/insular-core/src/template/analyze/slot.rs`) treats any non-empty default slot as content that needs a `<slot>`. Authors had to add a dummy default `<slot>` to the component (documented in 4c9174f).

Fix: the diagnostic should only fire when the default slot carries something other than whitespace. A whitespace-only text node (every chunk static and trimming to empty) has no content and is never rendered because the component has no default `<slot>`, so validation should ignore it.

Done when:
- a named-slots-only component invoked with newlines/indentation around `<template slot="…">` children passes check and build, in markdown and HTML pages;
- real default content (text, element, interpolation) still reports `component `<name>` has no default `<slot>``;
- tests cover whitespace-only default content (no diagnostic) and non-whitespace default content (diagnostic);
- `crates/insular-cli/docs/markdown.md` no longer tells authors to add a dummy `<slot>`; `./scripts/check.sh` passes at 100% lines/functions.

## Done evidence

slot.rs ignores whitespace-only text and comments in has_unmatched_default_slot; analyzer + site build tests; docs updated; commit 663daf3

## Done evidence

Commit 663daf3: `has_unmatched_default_slot` now fires only when the default slot has a node that is not whitespace-only text or a comment (`is_trivia` in `crates/insular-core/src/template/analyze/slot.rs`), matching the renderer which already treats whitespace-only caller content as empty. Tests: `whitespace_and_comments_in_a_named_slot_only_component_are_not_default_content` and `real_default_content_in_a_named_slot_only_component_is_an_error` (analyzer, element/text/interpolation) plus `markdown_and_html_pages_invoke_a_named_slots_only_component_across_lines` (site build, check empty and slots rendered). `crates/insular-cli/docs/markdown.md` and `patterns.md` no longer advise a dummy default `<slot>`. `./scripts/check.sh` passed in the pre-commit hook (100% lines/functions). Follow-up: adabwahisab 8203d82 dropped the three dummy `<slot></slot>` workarounds.
