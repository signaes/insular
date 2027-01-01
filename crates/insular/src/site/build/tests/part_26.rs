use super::*;

fn sidecar_site(types: &str) -> PathBuf {
    let dir = make_temp();
    write_file(&dir, "insular.json", r#"{"prop_check":"lenient"}"#);
    write_file(
        &dir,
        "components/card.html",
        "<article>{{ label }}<slot></slot></article>",
    );
    write_file(&dir, "components/card.types.ts", types);
    dir
}

#[test]
fn sidecar_enables_template_prop_checking_and_still_renders() {
    let dir =
        sidecar_site(r#"export type Props = { label: string; tone?: "neutral" | "accent" };"#);
    write_file(
        &dir,
        "pages/index.html",
        "<link rel=\"insular-import\" href=\"../components/card.html\">\n<card label=\"Hi\" tone=\"accent\" class=\"x\"></card>",
    );
    write_file(
        &dir,
        "pages/bad.html",
        "<link rel=\"insular-import\" href=\"../components/card.html\">\n<card tone=\"loud\" extra=\"1\"></card>",
    );

    let site = Site::load(&dir).unwrap();
    let diagnostics = site.check();
    assert!(
        diagnostics.iter().all(|d| d.path == *"pages/bad.html"),
        "{diagnostics:?}"
    );
    for expected in [
        "missing required prop `label` on component `<card>`",
        "unknown prop `extra` on component `<card>`",
        "prop `tone` must be one of neutral, accent; got \"loud\"",
    ] {
        assert!(
            diagnostics
                .iter()
                .any(|diagnostic| diagnostic.message.contains(expected)),
            "missing `{expected}` in {diagnostics:?}"
        );
    }

    write_file(
        &dir,
        "pages/bad.html",
        "<link rel=\"insular-import\" href=\"../components/card.html\">\n<card label=\"Good\" tone=\"neutral\"></card>",
    );
    let site = Site::load(&dir).unwrap();
    assert!(site.check().is_empty(), "{:?}", site.check());
    let report = site.build(&BuildOptions::default()).unwrap();
    let index = std::fs::read_to_string(report.out.join("index.html")).unwrap();
    assert!(index.contains(">Hi</article>"), "{index}");
    let bad = std::fs::read_to_string(report.out.join("bad/index.html")).unwrap();
    assert!(bad.contains(">Good</article>"), "{bad}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn invalid_sidecar_reports_located_diagnostics_and_fails_build() {
    let dir = sidecar_site("export const value = 1;\nexport type Props = string;\n");
    write_file(&dir, "pages/index.html", "<p>Hi</p>");

    let site = Site::load(&dir).unwrap();
    let diagnostics = site.check();
    assert!(
        diagnostics
            .iter()
            .any(|diagnostic| diagnostic.path == *"components/card.types.ts"
                && diagnostic.message.contains("value exports are not allowed")),
        "{diagnostics:?}"
    );
    assert!(
        diagnostics.iter().any(|diagnostic| diagnostic
            .message
            .contains("must be an object type literal")),
        "{diagnostics:?}"
    );

    let error = site.build(&BuildOptions::default()).unwrap_err();
    assert!(
        error.to_string().contains("components/card.types.ts"),
        "{error}"
    );
    assert!(!dir.join("dist").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn directory_component_sidecar_lives_at_types_ts_and_checks_versioned_imports() {
    let dir = make_temp();
    write_file(
        &dir,
        "components/widget/manifest.json",
        r#"{"name":"widget","version":"1.0.0"}"#,
    );
    write_file(
        &dir,
        "components/widget/widget.html",
        "<span>{{ label }}</span>",
    );
    write_file(
        &dir,
        "components/widget/types.ts",
        "export type Props = { label: string };\n",
    );
    write_file(
        &dir,
        "components/widget/dist/v1.0.0/manifest.json",
        r#"{"name":"widget","version":"1.0.0"}"#,
    );
    write_file(
        &dir,
        "components/widget/dist/v1.0.0/widget.html",
        "<span>v1</span>",
    );
    write_file(
        &dir,
        "components/widget/dist/v1.0.0/types.ts",
        "export type Props = { label: string };\n",
    );
    write_file(
        &dir,
        "pages/index.html",
        r#"<link rel="insular-import" href="../components/widget"><widget :version="1.0.0" label="ok"></widget>"#,
    );
    write_file(
        &dir,
        "pages/bad.html",
        r#"<link rel="insular-import" href="../components/widget"><widget :version="1.0.0" extra="no"></widget>"#,
    );

    let site = Site::load(&dir).unwrap();
    let diagnostics = site.check();
    assert!(
        diagnostics
            .iter()
            .any(|diagnostic| diagnostic.path == *"pages/bad.html"
                && diagnostic
                    .message
                    .contains("unknown prop `extra` on component `<widget>`")),
        "{diagnostics:?}"
    );
    assert!(
        diagnostics.iter().any(|diagnostic| diagnostic
            .message
            .contains("missing required prop `label` on component `<widget>`")),
        "{diagnostics:?}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
