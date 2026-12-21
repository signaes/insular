+++
id = "insular-0073"
title = "mrk-css 0.2.0: audit and migrate API usage"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-21T00:12:27Z"
+++

Migrate insular source to the mrk-css 0.2.0 API changes.

Tasks:
- Search crates/examples for every affected usage: `Length::px/em/rem/ex/ch/cap/rcap/lh/rlh/vw/vh/...`, `Length::pct/inches/...`, `Length::from(`, implicit `From<f32/f64/i32/u32>` for Length, `LengthUnit::Percentage`, all `LengthUnit` matches, and `Length::new`.
- Fix call sites without changing behavior or silent defaults: Option -> `.ok()?`/explicit handling; Result -> `?` or context mapping; never substitute 0px or clamp NaN/infinity; no unwrap/expect/panic on fallible input in production. Rename `LengthUnit::Percentage` to `Percent`; add wildcard `_ => ...` arms to `LengthUnit` matches because it is `#[non_exhaustive]`.
- Verify unaffected mrk-css APIs used by insular (`Color::hex`, `parse_stylesheet_fallible`, `StyleSheet`, selectors/at-rules) still compile and behave identically; add/update tests for any changed code.
- Record exact files/changes and tests.

## Done evidence

Migrated mrk-css 0.2.0 API usage: Color::hex/parse_stylesheet_fallible/StyleSheet/selectors/at-rules compile unchanged; imported mrk_css::Renderable for StyleSheet::render; no Length/LengthUnit call sites exist in insular. Updated mrk 0.11 API call sites (TagName/AttributeName/AttributeValue, KeyValue single-value, generated macro code). Full scripts/check.sh exit 0.
