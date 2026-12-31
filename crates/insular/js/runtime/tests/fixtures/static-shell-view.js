import {
  and,
  attrValue,
  coalesce,
  concat,
  conditional,
  equal,
  get,
  greater,
  greaterEqual,
  h,
  less,
  lessEqual,
  normalizeClass,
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
