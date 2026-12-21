import {
  and,
  attrValue,
  coalesce,
  concat,
  equal,
  get,
  greater,
  greaterEqual,
  h,
  less,
  lessEqual,
  not,
  or,
  raw,
  text,
  toList,
  truthy,
} from "@insular/runtime";

export default function view(model, send) {
  return h("article", { class: "counter", "data-testid": "static-shell" }, [
      h("button", { disabled: true }, "-"),
      h("span", {}, "0"),
    ]);
}
