+++
id = "insular-0078"
title = "mrk 0.11.1: migrate breaking API usage"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-21T00:14:44Z"
+++

Migrate insular source to mrk 0.11.x breaking changes (see ../mrk/README.md Migration from 0.10):
- `Element.name` is now `TagName`, `Attribute.key` is now `AttributeName`, and `AttributeType::KeyValue` stores only `AttributeValue` (the key lives on `Attribute`).
- Typed wrappers (`html::*`, `svg::*`) keep inner `Element` private; convert with From/Into or render directly.
- `Display` impls for `Element`, `Node`, `Attribute` were removed; use `Renderable::render`/`.render()` for markup and `Debug` for struct repr.
- Typed attribute setters accept `impl Into<AttributeValue>`.
- `HtmlInput::datalist` alias removed; use `list`. `SvgAnimateMotion::rotate_count` renamed to `rotate`.

Tasks:
- Update all usages in insular-core, insular, insular-email, insular-macros, insular-cli and tests (Element/Attribute construction, name/key comparisons, AttributeType matches, render calls, HTML/SVG builders).
- Preserve exact rendered output/behavior; update tests as needed; no weakened assertions; add/update tests for changed code.
- Verify with cargo fmt/clippy/test workspace and coverage 100% lines/functions.

## Done evidence

Migrated mrk 0.11.1 breaking APIs across insular-core/insular/insular-macros/insular-email: TagName/AttributeName/AttributeValue, single-value AttributeType::KeyValue, generated builder Element/TagName, attribute key as_str, Renderable imports; updated SVG expected outputs to closing tags per mrk 0.11; updated sibling mrk-html/mrk-components to mrk 0.11 API. Full scripts/check.sh exit 0.
