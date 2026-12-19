+++
id = "insular-0024"
title = "Add multi-column band example and breakpoint collapse rule (HTML-02 / HTML-04)"
state = "done"
owner = "html-responsive"
attempts = 1
created = "2026-12-18T17:23:51Z"
+++

Follow-up from insular-0017: no example page carries `data-band` markup and no CSS breakpoint rule exists for band collapse, so the `[data-band]` collapse assertion in js/e2e/tests/responsive.spec.ts is currently vacuous.

Add a real multi-column band example to the example site/gallery, add the responsive rule that collapses it to one column below the breakpoint, and verify the assertion is meaningful at 375/768/1440.

Acceptance: the responsive spec exercises an actual two-column band that collapses to one column.
