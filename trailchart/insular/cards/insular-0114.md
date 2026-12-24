+++
id = "insular-0114"
title = "Report invalid component config instead of defaulting to global scope"
state = "idle"
created = "2026-12-24T15:43:02Z"
+++

GEN-02, GEN-06. crates/insular-core/src/template/component_config.rs:45-79: load/parse return ComponentConfig::default() on unreadable file, invalid JSON, non-object JSON, or unknown css.scope, and unwrap_or_default() silently turns an invalid scope into CssScope::Global (tests even assert ignores_unknown_scope). An unknown name must be an error naming it, never a silent default. Conforming: load returns Result<ComponentConfig, ComponentConfigError> (missing file still Ok(default)); malformed JSON, wrong field type, unknown scope, and unknown keys return typed errors that the analyzer reports with file:line:col. Verify with table tests for valid/missing/malformed/unknown-scope config and an analyzer test that a bad card.config.json produces a diagnostic; run cargo test -p insular-core.
