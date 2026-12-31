import { and, coalesce, conditional, equal, get, greater, greaterEqual, less, lessEqual, not, or, toList, truthy } from "./expr.js";
import { attrValue, concat, h, motionVNode, normalizeClass, raw, text } from "./vdom.js";

export default function view(model, send) {
  return motionVNode({ animate: { opacity: 1 }, initial: { opacity: 0 } }, "x");
}
