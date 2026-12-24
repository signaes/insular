use super::js::js_string_literal;
use super::*;
use insular_core::template::analyze::analyze;
use std::path::Path;

fn analyze_component(source: &str) -> Template {
    analyze(source, Path::new("components/test.html")).expect("analyze should succeed")
}

mod part_01;
mod part_02;
mod part_03;
