import { h, text } from "@insular/runtime";

export default function view(model, send) {
  return h("article", { class: "counter", "data-testid": "static-shell" }, [
    h("button", { disabled: true }, "-"),
    h("span", {}, "0")
  ]);
}
