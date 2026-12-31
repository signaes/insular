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
  motionVNode,
  normalizeClass,
  not,
  or,
  raw,
  text,
  toList,
  truthy,
} from "@insular/runtime";

export default function view(model, send) {
  return motionVNode({ animate: { opacity: 1, y: 0 }, as: "article", initial: { opacity: 0, y: 12 }, transition: { duration: 0.15, easing: "ease-out" }, while_hover: { scale: 1.04 }, while_tap: { scale: 0.96 }, class: "motion-card" }, [
      h("h3", { class: "motion-card__title" }, concat(get(model, "title"))),
      h("p", { class: "motion-card__body" }, concat(get(model, "body"))),
    ]);
}
