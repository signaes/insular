use super::*;
use insular_core::template::prop_schema::ComponentPropKind;

fn temp_dir(name: &str) -> PathBuf {
    static COUNTER: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let dir = std::env::temp_dir().join(format!(
        "insular-types-sidecar-{}-{name}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write(dir: &Path, relative: &str, content: &str) -> PathBuf {
    let path = dir.join(relative);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    std::fs::write(&path, content).unwrap();
    path
}

#[test]
fn sidecar_path_follows_flat_directory_and_versioned_conventions() {
    assert_eq!(
        sidecar_path(Path::new("components/card.html")),
        PathBuf::from("components/card.types.ts")
    );
    assert_eq!(
        sidecar_path(Path::new("components/icons/arrow.svg")),
        PathBuf::from("components/icons/arrow.types.ts")
    );
    assert_eq!(
        sidecar_path(Path::new("components/card/card.html")),
        PathBuf::from("components/card/types.ts")
    );
    assert_eq!(
        sidecar_path(Path::new("components/card/card.svg")),
        PathBuf::from("components/card/types.ts")
    );
    assert_eq!(
        sidecar_path(Path::new("components/tool.html")),
        PathBuf::from("components/tool.types.ts")
    );
    assert_eq!(sidecar_path(Path::new("")), PathBuf::from(""));

    let dir = temp_dir("versioned-path");
    write(
        &dir,
        "components/button/dist/v1.0.0/manifest.json",
        r#"{"name":"button","version":"1.0.0"}"#,
    );
    let versioned = write(
        &dir,
        "components/button/dist/v1.0.0/button.html",
        "<button></button>",
    );
    assert_eq!(
        sidecar_path(&versioned),
        dir.join("components/button/dist/v1.0.0/types.ts")
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn parses_type_alias_props_with_every_supported_kind() {
    let source = r#"import type { External } from "./external.ts";
type Local = { nested: string };
export type Other = "x" | "y";
export type { Other };
export type { Other as Reexported } from "./other.ts";
export type * from "./other.ts";
export type Props = {
  label: string;
  tone?: "neutral" | "accent" | "neutral";
  count: number;
  disabled: boolean;
  single: "one";
  parenthesized: (string);
  parenthesizedUnion: ("a" | "b");
  numericLiteral: 1;
  mixedUnion: string | "a";
  mixedNumberUnion: 1 | "a";
  parenthesizedMember: ("a") | "b";
  object: { x: string };
  anything?: any;
  quoted: string;
  "hyphen-key"?: number;
  noType;
};
"#;
    let props = parse_source(source, Path::new("card.types.ts")).unwrap();
    assert_eq!(props.props().len(), 16);
    assert_eq!(props.prop("label").unwrap().kind, ComponentPropKind::String);
    assert_eq!(
        props.prop("tone").unwrap().kind,
        ComponentPropKind::StringLiterals(vec!["neutral".to_string(), "accent".to_string()])
    );
    assert!(props.prop("tone").unwrap().optional);
    assert_eq!(props.prop("count").unwrap().kind, ComponentPropKind::Number);
    assert_eq!(
        props.prop("disabled").unwrap().kind,
        ComponentPropKind::Boolean
    );
    assert_eq!(
        props.prop("single").unwrap().kind,
        ComponentPropKind::StringLiterals(vec!["one".to_string()])
    );
    assert_eq!(
        props.prop("parenthesized").unwrap().kind,
        ComponentPropKind::String
    );
    assert_eq!(
        props.prop("parenthesizedUnion").unwrap().kind,
        ComponentPropKind::StringLiterals(vec!["a".to_string(), "b".to_string()])
    );
    assert_eq!(
        props.prop("numericLiteral").unwrap().kind,
        ComponentPropKind::Any
    );
    assert_eq!(
        props.prop("mixedUnion").unwrap().kind,
        ComponentPropKind::Any
    );
    assert_eq!(
        props.prop("mixedNumberUnion").unwrap().kind,
        ComponentPropKind::Any
    );
    assert_eq!(
        props.prop("parenthesizedMember").unwrap().kind,
        ComponentPropKind::StringLiterals(vec!["a".to_string(), "b".to_string()])
    );
    assert_eq!(props.prop("object").unwrap().kind, ComponentPropKind::Any);
    assert_eq!(props.prop("anything").unwrap().kind, ComponentPropKind::Any);
    assert_eq!(
        props.prop("quoted").unwrap().type_text,
        "string",
        "type source text is preserved"
    );
    assert_eq!(props.prop("hyphen-key").unwrap().type_text, "number");
    assert_eq!(props.prop("noType").unwrap().type_text, "unknown");
}

#[test]
fn parses_simple_interface_props() {
    let source = r#"export interface Props {
  label: string;
  tone?: "neutral" | "accent";
}"#;
    let props = parse_source(source, Path::new("card.types.ts")).unwrap();
    assert_eq!(props.props().len(), 2);
    assert!(props.prop("tone").unwrap().optional);
    assert_eq!(
        props.prop("tone").unwrap().kind,
        ComponentPropKind::StringLiterals(vec!["neutral".to_string(), "accent".to_string()])
    );
}

#[test]
fn reports_parse_and_shape_errors_with_locations() {
    let parse_error =
        parse_source("export type Props = {", Path::new("card.types.ts")).unwrap_err();
    assert!(
        parse_error[0].message.contains("types sidecar parse error"),
        "{parse_error:?}"
    );
    assert_eq!(parse_error[0].line, 1);

    let missing =
        parse_source("export type Other = { a: string };", Path::new("x.ts")).unwrap_err();
    assert!(
        missing[0]
            .message
            .contains("must export a type-only `Props`"),
        "{missing:?}"
    );

    let non_literal = parse_source("export type Props = string;", Path::new("x.ts")).unwrap_err();
    assert!(
        non_literal[0]
            .message
            .contains("`Props` must be an object type literal"),
        "{non_literal:?}"
    );

    let generic = parse_source(
        "export type Props<T> = { label: string };",
        Path::new("x.ts"),
    )
    .unwrap_err();
    assert!(
        generic[0].message.contains("no type parameters"),
        "{generic:?}"
    );

    let interface_extends = parse_source(
        "export interface Props extends Base { label: string }",
        Path::new("x.ts"),
    )
    .unwrap_err();
    assert!(
        interface_extends[0]
            .message
            .contains("no extends or type parameters"),
        "{interface_extends:?}"
    );

    let interface_generic = parse_source(
        "export interface Props<T> { label: string }",
        Path::new("x.ts"),
    )
    .unwrap_err();
    assert!(
        interface_generic[0]
            .message
            .contains("no extends or type parameters"),
        "{interface_generic:?}"
    );
}

#[test]
fn reports_invalid_members_and_keys_in_one_pass() {
    let source = r#"export type Props = {
  [key: string]: string;
  method(): void;
  label: string;
  1: number;
  ["computed"]: string;
  label: number;
};"#;
    let diagnostics = parse_source(source, Path::new("card.types.ts")).unwrap_err();
    let messages: Vec<&str> = diagnostics.iter().map(|d| d.message.as_str()).collect();
    assert_eq!(
        messages
            .iter()
            .filter(|message| message.contains("unsupported prop signature"))
            .count(),
        2,
        "{messages:?}"
    );
    assert_eq!(
        messages
            .iter()
            .filter(|message| message.contains("unsupported prop key"))
            .count(),
        2,
        "{messages:?}"
    );
    assert!(
        messages
            .iter()
            .any(|message| message.contains("duplicate prop `label`")),
        "{messages:?}"
    );
    assert!(
        diagnostics
            .iter()
            .all(|d| d.path == Path::new("card.types.ts"))
    );
    assert!(diagnostics.iter().all(|d| d.line >= 1 && d.column >= 1));
}

#[test]
fn rejects_value_imports_exports_and_statements() {
    let cases = [
        (
            "import value from \"./x.ts\";\nexport type Props = {};",
            "value imports are not allowed",
            "import value",
        ),
        (
            "export type Props = {};\nexport const value = 1;",
            "value exports are not allowed",
            "export const",
        ),
        (
            "export type Props = {};\nexport { value };",
            "value exports are not allowed",
            "export {",
        ),
        (
            "export type Props = {};\nexport * from \"./x.ts\";",
            "value exports are not allowed",
            "export *",
        ),
        (
            "export type Props = {};\nexport { value } from \"./x.ts\";",
            "value exports are not allowed",
            "export {",
        ),
        (
            "export type Props = {};\nconst value = 1;",
            "only type declarations, type-only imports and type-only exports are allowed",
            "const value",
        ),
    ];
    for (source, expected, _label) in cases {
        let diagnostics = parse_source(source, Path::new("card.types.ts")).unwrap_err();
        assert!(
            diagnostics
                .iter()
                .any(|diagnostic| diagnostic.message.contains(expected)),
            "source {source:?} expected {expected:?}: {diagnostics:?}"
        );
    }
}

#[test]
fn parse_file_and_load_props_handle_missing_valid_and_invalid_sidecars() {
    let dir = temp_dir("load-props");
    let missing = dir.join("missing.types.ts");
    let err = parse_file(&missing).unwrap_err();
    assert!(
        err[0].message.contains("cannot read types sidecar"),
        "{err:?}"
    );

    write(&dir, "card.html", "<div></div>");
    assert!(load_props(&dir.join("card.html")).is_none());

    let sidecar = write(
        &dir,
        "card.types.ts",
        "export type Props = { label: string };\n",
    );
    let props = parse_file(&sidecar).unwrap();
    assert_eq!(props.props().len(), 1);
    assert_eq!(load_props(&dir.join("card.html")).unwrap().props().len(), 1);

    write(&dir, "card.types.ts", "export type Props = string;\n");
    assert!(load_props(&dir.join("card.html")).is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn load_sidecars_scans_flat_directory_versioned_svg_and_nested_components() {
    let root = temp_dir("site");
    write(&root, "components/card.html", "<article></article>");
    write(
        &root,
        "components/card.types.ts",
        "export type Props = { label: string };\n",
    );
    write(&root, "components/widget/widget.html", "<div></div>");
    write(
        &root,
        "components/widget/types.ts",
        "export type Props = { tone: \"a\" | \"b\" };\n",
    );
    write(&root, "components/nested/rule.html", "<hr />");
    write(
        &root,
        "components/nested/rule.types.ts",
        "export type Props = { size: number };\n",
    );
    write(&root, "components/icon.svg", "<svg></svg>");
    write(
        &root,
        "components/icon.types.ts",
        "export type Props = { name: string };\n",
    );
    write(
        &root,
        "components/button/manifest.json",
        r#"{"name":"button","version":"1.0.0"}"#,
    );
    write(&root, "components/button/button.html", "<button></button>");
    write(
        &root,
        "components/button/types.ts",
        "export type Props = { label: string };\n",
    );
    write(
        &root,
        "components/button/dist/v1.0.0/manifest.json",
        r#"{"name":"button","version":"1.0.0"}"#,
    );
    write(
        &root,
        "components/button/dist/v1.0.0/button.html",
        "<button></button>",
    );
    write(
        &root,
        "components/button/dist/v1.0.0/types.ts",
        "export type Props = { label: string; v2?: boolean };\n",
    );
    write(&root, "components/plain.html", "<span></span>");
    write(&root, "components/readme.txt", "not a component");
    write(&root, "components/.hidden/hidden.html", "<span></span>");
    write(
        &root,
        "components/.hidden/hidden.types.ts",
        "export type Props = string;\n",
    );

    let components_root = root.join("components");
    let (aliases, diagnostics) = load_sidecars(&root, &components_root, Aliases::new());
    assert!(diagnostics.is_empty(), "{diagnostics:?}");
    assert!(
        aliases
            .prop_schema(&components_root.join("card.html"))
            .is_some()
    );
    assert!(
        aliases
            .prop_schema(&components_root.join("widget/widget.html"))
            .is_some()
    );
    assert!(
        aliases
            .prop_schema(&components_root.join("nested/rule.html"))
            .is_some()
    );
    assert!(
        aliases
            .prop_schema(&components_root.join("icon.svg"))
            .is_some()
    );
    assert!(
        aliases
            .prop_schema(&components_root.join("button/button.html"))
            .is_some()
    );
    assert!(
        aliases
            .prop_schema(&components_root.join("button/dist/v1.0.0/button.html"))
            .is_some()
    );
    assert!(
        aliases
            .prop_schema(&components_root.join("plain.html"))
            .is_none()
    );
    assert!(
        aliases
            .prop_schema(&components_root.join(".hidden/hidden.html"))
            .is_none()
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn load_sidecars_reports_invalid_sidecars_relative_to_the_site_root() {
    let root = temp_dir("invalid-site");
    write(&root, "components/card.html", "<article></article>");
    write(
        &root,
        "components/card.types.ts",
        "export type Props = string;\n",
    );
    let components_root = root.join("components");
    let (aliases, diagnostics) = load_sidecars(&root, &components_root, Aliases::new());
    assert!(
        aliases
            .prop_schema(&components_root.join("card.html"))
            .is_none()
    );
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(
        diagnostics[0].path,
        PathBuf::from("components/card.types.ts")
    );
    assert_eq!(diagnostics[0].line, 1);
    assert!(diagnostics[0].column >= 1);
    assert!(
        diagnostics[0]
            .message
            .contains("`Props` must be an object type literal")
    );

    let missing_root = root.join("missing");
    let (_, empty) = load_sidecars(&root, &missing_root, Aliases::new());
    assert!(empty.is_empty());
    let _ = std::fs::remove_dir_all(&root);
}

#[test]
fn component_files_ignores_hidden_and_non_component_entries() {
    let dir = temp_dir("files");
    write(&dir, "b.html", "");
    write(&dir, "a.svg", "");
    write(&dir, "note.md", "");
    write(&dir, ".dot.html", "");
    let files = component_files(&dir);
    assert_eq!(files, vec![dir.join("a.svg"), dir.join("b.html")]);
    assert!(component_files(&dir.join("missing")).is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}
