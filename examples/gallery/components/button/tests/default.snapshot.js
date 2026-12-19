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
  return truthy(not(get(model, "hidden"))) ? h("button", { type: "button", class: concat("button ", get(model, "variant")) }, concat("\n  ", get(model, "label"), "\n")) : null;
}
