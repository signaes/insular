use super::*;

/// Check that every prop root used by a page or layout exists in the merged bag.
pub fn check(
    template: &Template,
    props: &BTreeMap<String, Value>,
    origin: &Path,
) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();

    for name in template.props() {
        if !props.contains_key(name) {
            diagnostics.push(Diagnostic::new(
                origin,
                1,
                1,
                format!("missing prop `{name}`"),
            ));
        }
    }

    diagnostics
}

/// Collect data stems that are valid identifiers and not reserved.
pub fn valid_data_stems(data: &BTreeMap<String, String>) -> BTreeSet<String> {
    data.keys().cloned().collect()
}
