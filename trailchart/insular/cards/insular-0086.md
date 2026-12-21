+++
id = "insular-0086"
title = "Migrate DESIGN.md parsing to design-md 0.2.0 generic API"
state = "done"
owner = "opencode"
attempts = 1
created = "2026-12-21T08:15:12Z"
+++

design-md 0.2.0 adds `parse_generic`, `GenericDoc`, flatten/resolve/to_css, matching insular's generic Google Labs DESIGN.md behavior.

Tasks:
- Add workspace dependency `design-md = "0.2.0"` and `crates/insular/Cargo.toml` `design-md = { workspace = true }`.
- Replace `crates/insular/src/site/design/` YAML/flatten/names/frontmatter implementation with a thin wrapper over `design_md::parse_generic`, `GenericDoc::flatten`, `resolve_references`, `front_matter_range`, and `format_font_family`.
- Preserve public API (`DesignSystem { path, tokens }`, load/to_css, front_matter_range, format_font_family) where practical; update DesignError to wrap design-md GenericErrors and keep error context.
- Update design tests for generic fixtures, malformed/unclosed frontmatter, invalid token shapes, missing file/I/O, CSS output/references; ensure 100% line/function coverage in insular crate.
- Update PLAN decision log and research dependency notes; run fmt/clippy/test/doc/coverage/scripts/check.sh.

## Done evidence

Added design-md 0.2.0 workspace/insular dependency; replaced local serde_yaml DESIGN.md flattening with design_md::parse_generic/GenericDoc::flatten/resolve_references/front_matter_range/format_font_family; removed flatten/frontmatter/names modules; preserved DesignSystem public fields/load/to_css and legacy DesignError variants with new Generic variant; updated table-driven tests. Full scripts/check.sh exit 0.
