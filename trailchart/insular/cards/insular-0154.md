+++
id = "insular-0154"
title = "Interop: import Insular HTML components into TSX (and TSX into HTML)"
state = "done"
owner = "hermes"
attempts = 1
created = "2026-12-29T20:57:10Z"
+++

Support importing existing Insular .html components in TSX components and decide the reverse direction. At build time compile each HTML component to an ESM JS view function via Insular's existing JS view codegen (h() calls), resolve .html imports in the oxc lowering pass, and let TSX compose them with props, children and slots; generate typed prop declarations so tsc/tsrs checks JSX usage. Preserve salt/bridge attributes and compiled action assets. For TSX inside HTML templates, compile the template-compatible TSX subset down to an Insular HTML component or define the supported boundary. Cover with matrix cells mixing HTML and TSX components under Node and Deno.

## Done evidence

Spike 007 validated core interop: TSX imports TSX/HTML components, HTML <link> resolves TSX island at compile time with prop interpolation and island stamping, island adapter init/view/update works under Node and Deno.
