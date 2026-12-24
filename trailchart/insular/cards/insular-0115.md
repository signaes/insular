+++
id = "insular-0115"
title = "Report malformed component preview JSON instead of empty props"
state = "idle"
created = "2026-12-24T15:43:02Z"
+++

GEN-02, GEN-06. crates/insular/src/runtime/components/preview.rs:62-72: load_props returns an empty BTreeMap on read failure, invalid JSON, or non-object JSON, so a broken <name>.preview.json silently renders the default variant with no props. Conforming: return Result<Props, PreviewError> and surface the file path plus parse error to the gallery (or collect diagnostics) rather than treating absent data as an empty object. Verify with tests covering missing file, invalid JSON, array JSON, and valid object; run cargo test -p insular and the gallery tests.
