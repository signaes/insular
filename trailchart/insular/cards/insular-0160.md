+++
id = "insular-0160"
title = "Lower TSX render to Insular HTML templates with props loops and conditionals"
state = "in_progress"
owner = "hermes"
claimed_at = "2026-12-29T22:03:35Z"
attempts = 1
created = "2026-12-29T21:53:49Z"
+++

Replace the initial-state sentinel template hack with a real TSX-to-template lowering: support props interpolation, conditionals, list mapping and state initial/variants server rendering with correct escaping and parity against client render; integrate into site::tsx and verify server markup matches client cells.
