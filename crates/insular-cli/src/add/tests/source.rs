use super::*;
use crate::add::fetch::ResolvedSourceKind;

#[test]
fn parses_http_url_with_version_suffix() {
    let source = Source::parse("https://example.com/components/button/v1.0.0/").unwrap();

    assert!(matches!(source, Source::Url { .. }));
    assert_eq!(
        source.canonical(),
        "https://example.com/components/button/v1.0.0"
    );
    assert_eq!(source.base(), "https://example.com/components/button");

    let resolved = source.resolve().unwrap();

    assert!(matches!(resolved.kind, ResolvedSourceKind::Url(_)));
    assert_eq!(resolved.version.as_deref(), Some("1.0.0"));
}

#[test]
fn parses_http_url_without_version_suffix() {
    let source = Source::parse("https://example.com/components/button").unwrap();

    assert!(matches!(source, Source::Url { .. }));
    assert_eq!(source.canonical(), "https://example.com/components/button");
    assert_eq!(source.base(), "https://example.com/components/button");

    let resolved = source.resolve().unwrap();

    assert!(matches!(resolved.kind, ResolvedSourceKind::Url(_)));
    assert_eq!(resolved.version, None);
}

#[test]
fn parses_path_with_version_suffix() {
    let source = Source::parse("./components/button/v2.1.0").unwrap();

    assert!(matches!(source, Source::Path { .. }));
    assert_eq!(source.canonical(), "./components/button/v2.1.0");
    assert_eq!(source.base(), "./components/button");

    let resolved = source.resolve().unwrap();

    assert!(matches!(resolved.kind, ResolvedSourceKind::Path(_)));
    assert_eq!(resolved.version.as_deref(), Some("2.1.0"));
}
