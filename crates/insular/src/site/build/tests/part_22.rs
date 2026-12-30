use super::*;

const VERSIONED_CARD: &str = r#"import { defineComponent, state } from "@insular/runtime";
type Props = { title: string };
type CardState = { kind: "idle" };
const cardState = state<CardState>()({ initial: { kind: "idle" }, variants: [{ kind: "idle" }] });
const render = ({ props }: { props: Props; state: CardState }) => (
  <article class="card"><h2>{props.title}</h2></article>
);
export const Card = defineComponent<Props, CardState>({
  name: "card",
  state: cardState,
  transitions: {},
  render,
});
export default Card;
"#;

#[test]
fn site_renders_a_versioned_tsx_component_added_from_a_package() {
    let dir = make_temp();
    write_file(&dir, "insular.json", "{}");
    write_file(
        &dir,
        "components/card/manifest.json",
        r#"{"name":"card","version":"1.0.0"}"#,
    );
    write_file(
        &dir,
        "components/card/dist/v1.0.0/manifest.json",
        r#"{"name":"card","version":"1.0.0","hash":"h","files":{"card.tsx":"h"}}"#,
    );
    write_file(&dir, "components/card/dist/v1.0.0/card.tsx", VERSIONED_CARD);
    write_file(
        &dir,
        "pages/index.html",
        "<link rel=\"insular-import\" href=\"{{ components('card') }}\" />\n<card title=\"Hello\"></card>\n",
    );

    let site = Site::load(&dir).unwrap();
    assert!(site.check().is_empty(), "{:?}", site.check());
    let report = site.build(&BuildOptions::default()).unwrap();
    let html = std::fs::read_to_string(report.out.join("index.html")).unwrap();
    assert!(html.contains(r#"<h2>Hello</h2>"#), "{html}");
    assert!(!report.out.join("tsx/card.js").exists());

    let _ = std::fs::remove_dir_all(&dir);
}
