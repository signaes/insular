/**
* Virtual DOM types and constructors.
*
* @module
*/
import { truthy } from "./expr.js";
const MOTION_KEYS = "initial animate exit variants transition whileHover whileTap whileFocus whileDrag drag layout scroll".split(" ");
const FORBIDDEN_MOTION_TAGS = "base body head html link meta noscript script slot style template title".split(" ");
const MOTION_TRANSFORM_KEYS = [
  "x",
  "y",
  "scale",
  "scaleX",
  "scaleY",
  "rotate"
];
function isForwardedMotionAttr(name) {
  return name === "class" || name === "id" || name === "style" || name === "key" || name.startsWith("data-") || name.startsWith("aria-");
}
function isMotionValues(value) {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}
function resolveMotionValues(config, key) {
  const value = config[key];
  if (isMotionValues(value)) {
    return value;
  }
  if (typeof value !== "string" || !isMotionValues(config.variants)) {
    return null;
  }
  const target = config.variants[value];
  return isMotionValues(target) ? target : null;
}
function motionNumber(value) {
  return typeof value === "number" && Number.isFinite(value) ? value : null;
}
function motionStyle(values) {
  const parts = [];
  const opacity = motionNumber(values.opacity);
  if (opacity !== null) {
    parts.push(`opacity:${opacity}`);
  }
  const transforms = [];
  for (const key of MOTION_TRANSFORM_KEYS) {
    const value = motionNumber(values[key]);
    if (value === null) {
      continue;
    }
    const format = key === "rotate" ? `rotate(${value}deg)` : key === "x" || key === "y" ? `translate${key.toUpperCase()}(${value}px)` : `${key}(${value})`;
    transforms.push(format);
  }
  if (transforms.length > 0) {
    parts.push(`transform:${transforms.join(" ")}`);
  }
  return parts.length > 0 ? parts.join(";") : null;
}
function stableJson(value) {
  if (Array.isArray(value)) {
    return `[${value.map(stableJson).join(",")}]`;
  }
  if (value && typeof value === "object") {
    const record = value;
    const entries = Object.keys(record).sort().map((key) => `${JSON.stringify(key)}:${stableJson(record[key])}`);
    return `{${entries.join(",")}}`;
  }
  return JSON.stringify(value) ?? "null";
}
function motionTag(value) {
  if (typeof value !== "string") {
    return "div";
  }
  const tag = value.trim().toLowerCase();
  return /^[a-z][a-z0-9-]*$/.test(tag) && !FORBIDDEN_MOTION_TAGS.includes(tag) ? tag : "div";
}
function mergeMotionStyle(base, value) {
  if (value === null || value === undefined || value === false) {
    return null;
  }
  if (value === true) {
    return "";
  }
  const text = typeof value === "string" ? value : String(value);
  return base ? `${base}; ${text}` : text;
}
/** Build the motion element VNode matching server-rendered motion markup. */
export function motionVNode(props, children = []) {
  const source = props ?? {};
  const config = {};
  const forwarded = {};
  let tag = "div";
  for (const key of Object.keys(source)) {
    const value = source[key];
    if (key === "as") {
      tag = motionTag(value);
      continue;
    }
    const canonical = key.replace(/[-_]([a-z])/g, (_, letter) => letter.toUpperCase());
    if (MOTION_KEYS.includes(canonical)) {
      if (value !== null && value !== undefined && value !== false) {
        config[canonical] = value;
      }
      continue;
    }
    if (isForwardedMotionAttr(key)) {
      forwarded[key] = value;
    }
  }
  const attrs = {};
  if (Object.keys(config).length > 0) {
    attrs["data-insular-motion"] = stableJson(config);
  }
  const initial = resolveMotionValues(config, "initial");
  let style = initial ? motionStyle(initial) : null;
  if (Object.hasOwn(forwarded, "style")) {
    style = mergeMotionStyle(style, forwarded.style);
    delete forwarded.style;
  }
  if (style !== null) {
    attrs.style = style;
  }
  Object.assign(attrs, forwarded);
  return h(tag, attrs, children);
}
/** Declarative motion component; use as `<Motion as="div" …>`. */
export function Motion(_props) {
  return null;
}
/** Create a fragment virtual node. */
export function fragment(...children) {
  return {
    kind: "fragment",
    children: normalizeChildren(children)
  };
}
export function h(tag, props = {}, children = [], ...rest) {
  props ??= {};
  const merged = rest.length > 0 ? [children, ...rest] : children;
  if (typeof tag !== "string") {
    if (isComponentDescriptor(tag)) {
      return {
        kind: "component",
        component: tag,
        props: normalizeProps(props),
        children: normalizeChildren(merged),
        key: props.key
      };
    }
    if (tag === Motion) {
      return motionVNode(props, merged);
    }
    return fragment(merged);
  }
  return {
    kind: "element",
    tag,
    props: normalizeProps(props),
    children: normalizeChildren(merged),
    key: props.key
  };
}
Object.assign(h, { fragment });
/**
* Normalize a `class` prop using Vue-style class normalization.
*
* Strings are kept, falsy entries are dropped, object maps keep truthy keys in
* sorted order, and nested arrays are flattened. Scalar booleans and `null`
* preserve attribute omission/bare semantics.
*
* @param value - Class value to normalize.
*/
export function normalizeClass(value) {
  if (typeof value === "string") {
    return value;
  }
  if (typeof value === "number") {
    return String(value);
  }
  if (value === true || value === false || value == null) {
    return attrValue(value);
  }
  if (!Array.isArray(value) && !isPlainObject(value)) {
    return null;
  }
  const names = [];
  collectClassNames(value, names);
  return names.join(" ");
}
function collectClassNames(value, names) {
  if (typeof value === "string") {
    if (value.length > 0) {
      names.push(value);
    }
    return;
  }
  if (Array.isArray(value)) {
    for (const item of value) {
      collectClassNames(item, names);
    }
    return;
  }
  if (!isPlainObject(value)) {
    return;
  }
  for (const name of Object.keys(value).sort()) {
    if (name.length > 0 && truthy(value[name])) {
      names.push(name);
    }
  }
}
function isPlainObject(value) {
  return value !== null && typeof value === "object" && !Array.isArray(value);
}
function normalizeProps(props) {
  const hasClassObject = typeof props.class === "object" && props.class !== null;
  const hasSalt = Boolean(props.salt && typeof props.salt === "object");
  const hasBridge = Boolean(props.bridge && typeof props.bridge === "object");
  if (!hasClassObject && !hasSalt && !hasBridge) {
    return props;
  }
  const next = { ...props };
  if (hasClassObject) {
    next.class = normalizeClass(next.class);
  }
  if (next.salt && typeof next.salt === "object") {
    const salt = next.salt;
    for (const [event, action] of Object.entries(salt)) {
      const spec = typeof action === "string" ? { a: [action] } : action && typeof action === "object" ? { a: [action.click, action.arg ?? {}] } : null;
      if (spec) {
        next[`data-insular-salt-${event}`] = JSON.stringify(spec);
      }
    }
    delete next.salt;
  }
  if (next.bridge && typeof next.bridge === "object") {
    next["data-insular-bridge-link"] = JSON.stringify(next.bridge);
    delete next.bridge;
  }
  return next;
}
/**
* Create a text virtual node.
*
* @param value - Value to render as escaped text.
*/
export function text(value) {
  return {
    kind: "text",
    value: stringify(value)
  };
}
/**
* Create a raw-HTML virtual node.
*
* @param html - HTML string rendered without escaping.
*/
export function raw(html) {
  return {
    kind: "raw",
    html: String(html ?? "")
  };
}
/** Expand nested fragments into concrete virtual nodes. */
export function flatten(nodes) {
  return nodes.flatMap((node) => node == null ? [] : node.kind === "fragment" ? flatten(node.children) : [node]);
}
function isComponentDescriptor(value) {
  if (typeof value === "function") {
    return typeof value.render === "function";
  }
  return typeof value === "object" && value !== null && typeof value.render === "function";
}
function normalizeChildren(children) {
  if (children == null) {
    return [];
  }
  if (!Array.isArray(children)) {
    return [toVNode(children)];
  }
  const result = [];
  for (const child of children) {
    if (child == null) {
      continue;
    }
    if (Array.isArray(child)) {
      result.push(...normalizeChildren(child));
    } else {
      result.push(toVNode(child));
    }
  }
  return result;
}
function toVNode(child) {
  if (typeof child === "object" && child != null) {
    return child;
  }
  return text(child);
}
/**
* Concatenate any number of values into a single string, treating `null` and
* `undefined` as empty strings. Used by generated views for text and attribute
* interpolation.
*
* @param values - Values to concatenate.
*/
export function concat(...values) {
  return values.map(stringify).join("");
}
/**
* Convert a value to an HTML attribute value matching the insular server-side
* semantics.
*
* - `true` becomes a bare attribute.
* - `false` and `null` are omitted (returned as `null`).
* - Everything else is stringified.
*
* @param value - Value to convert.
*/
export function attrValue(value) {
  if (value === true) {
    return true;
  }
  if (value === false || value == null) {
    return null;
  }
  return stringify(value);
}
function stringify(value) {
  if (value == null) {
    return "";
  }
  if (typeof value === "string") {
    return value;
  }
  if (typeof value === "number" || typeof value === "boolean") {
    return String(value);
  }
  return JSON.stringify(value);
}
