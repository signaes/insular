+++
id = "insular-0148"
title = "Spike TSX lowering to Insular HTML and salt"
state = "done"
owner = "hermes"
attempts = 1
created = "2026-12-29T19:05:00Z"
+++

Prototype a minimal TSX component transform (typed props, state { initial, variants }, pure render, salt/bridge props, no hooks or arbitrary JS) that lowers to the existing Insular component template plus salt bindings. Gate it against the props x state matrix: the compiled cells must match the spike-001 snapshots byte-for-byte or DOM-equivalently, proving the TSX layer is authoring syntax over the current render path rather than a second runtime.

Also prototype the local transition runtime boundary: from every declared state variant apply each transition with a synthetic event and assert the resulting state/command is valid, and verify one interaction end-to-end over server-emitted initial markup (targeted DOM patch vs morph).

## Done evidence

Spike 002 validated: TSX StatusRow compiled with tsc matches all 4 spike-001 matrix cells, emits salt/bridge/focused classes, transition closure holds, toggle renders expanded cell, and missing variant kind fails tsc.
