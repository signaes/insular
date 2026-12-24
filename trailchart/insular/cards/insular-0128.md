+++
id = "insular-0128"
title = "Move email built-in colors and spacing onto tokens"
state = "idle"
created = "2026-12-24T15:43:02Z"
+++

CSS-01, CSS-03, CSS-05. crates/insular-email/src/components.rs:19-85 and crates/insular-email/src/boilerplate.rs:31 hardcode raw hex colors (#ffffff, #333333, #000000, #0066cc, #dddddd), magic spacing/font sizes, and inline style attributes in generated email markup. CSS-01 requires tokens (a raw hex is a bug unless that line defines the token), CSS-03 requires OKLCH/contrast verification, and CSS-05 forbids inline style= in generated markup; email clients may require inline styles, but the values should still come from a token table. Conforming: define named color/spacing/type tokens (Rust constants or generated token source) in insular-email, render inline styles from them, and document the email-client inline-style exception in PLAN.md. Verify with tests asserting no raw hex literals in built-in templates and contrast checks for the token pairs; run cargo test -p insular-email and cargo run -p insular-cli -- check --css.
