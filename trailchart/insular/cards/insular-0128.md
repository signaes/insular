+++
id = "insular-0128"
title = "Move email built-in colors and spacing onto tokens"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-24T15:43:02Z"
+++

CSS-01, CSS-03, CSS-05. crates/insular-email/src/components.rs:19-85 and crates/insular-email/src/boilerplate.rs:31 hardcode raw hex colors (#ffffff, #333333, #000000, #0066cc, #dddddd), magic spacing/font sizes, and inline style attributes in generated email markup. CSS-01 requires tokens (a raw hex is a bug unless that line defines the token), CSS-03 requires OKLCH/contrast verification, and CSS-05 forbids inline style= in generated markup; email clients may require inline styles, but the values should still come from a token table. Conforming: define named color/spacing/type tokens (Rust constants or generated token source) in insular-email, render inline styles from them, and document the email-client inline-style exception in PLAN.md. Verify with tests asserting no raw hex literals in built-in templates and contrast checks for the token pairs; run cargo test -p insular-email and cargo run -p insular-cli -- check --css.

## Done evidence

Email built-in styles use named tokens; contrast and raw-literal tests added; gate green

## Implementation evidence

- **Token table**: `crates/insular-email/src/tokens.rs` defines named color (`color.surface`, `color.text`, `color.action.background`, `color.action.text`, `color.link`, `color.divider`), spacing (`space.none/sm/md/lg/xl`), radius, border, layout, and type tokens as the single source of raw values; `resolve_template` substitutes `[[token:name]]` placeholders and reports unknown/unterminated placeholders as errors.
- **Built-ins and boilerplate**: `components.rs` built-in templates reference tokens and `BuiltinDir::create` resolves them before writing temporary component files (errors name the tag and token); `boilerplate.rs` renders the body inline style from `SPACE_NONE` and `COLOR_SURFACE`. `color.divider` changed `#dddddd` → `#8c8c8c` for 3:1 contrast on white.
- **Tests**: `tokens.rs` table/resolution/error cases plus WCAG contrast checks (text, link, button pairs ≥ 4.5:1; divider ≥ 3:1); `components.rs` asserts no raw hex/length/font literals in built-in templates and rendered token values; `boilerplate.rs` and `template.rs` assert default output uses token values. `cargo test -p insular-email` passes (47 tests + doctest).
- **Docs/decisions**: `PLAN.md` §11 row 217 records the token table and CSS-05 inline-style exception; `plan/design-system.md`, `crates/insular-cli/docs/email.md`, and `README.md` document the tokens and email-client inline-style exception.
- **Gate**: `cargo run -p insular-cli -- check --css` passed across 21 stylesheets; full `./scripts/check.sh` serialized under `/tmp/insular-gate.lock` exited 0 (format, clippy incl. server/email features, workspace tests, docs, machete, audit, coverage, JS runtime/salt/e2e checks, example site and scaffold build).
