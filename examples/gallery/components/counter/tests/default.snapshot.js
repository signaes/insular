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
  return h("div", { class: "counter" }, [
      h("button", { class: "counter__button", "data-action": "decrement", type: "button" }, "-"),
      h("span", { class: "counter__value" }, concat(get(model, "count"))),
      h("button", { class: "counter__button", "data-action": "increment", type: "button" }, "+"),
    ]);
}
