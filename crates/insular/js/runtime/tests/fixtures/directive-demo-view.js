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
  return h("div", { class: "demo" }, [
      truthy(get(model, "show")) ? h("p", {}, "visible") : null,
      h("ul", {}, toList(get(model, "items")).map((item, _i) => h("li", {}, concat(get(item, "name"))))),
      h("span", {}, concat(get(model, "count"))),
    ]);
}
