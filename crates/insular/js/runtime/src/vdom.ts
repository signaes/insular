/**
 * Virtual DOM types and constructors.
 *
 * @module
 */

import { truthy } from "./expr.ts";

/** A virtual node: an element, a text node, raw HTML, a fragment, a component, or nothing. */
export type VNode =
  | ElementNode
  | TextNode
  | RawNode
  | FragmentNode
  | ComponentNode
  | null;

/** Motion values: numeric transform fields and opacity. */
export type MotionValues = Record<string, number>;

/** How initial motion declarations are delivered to the browser. */
export type MotionStyleMode = "stylesheet" | "inline";

let defaultMotionStyleMode: MotionStyleMode = "stylesheet";

/** Override the default motion style mode for later `motionVNode` calls. */
export function setMotionStyleMode(mode: MotionStyleMode): void {
  defaultMotionStyleMode = mode;
}

/** SVG stroke draw preset range for `pathDraw`. */
export interface MotionPathDraw {
  readonly from?: number;
  readonly to?: number;
}

/** SVG motion-along-path preset for `pathFollow`. */
export interface MotionPathFollow {
  readonly path: string;
  readonly from?: number;
  readonly to?: number;
}

/** Motion variant targets keyed by variant name. */
export type MotionVariants = Record<string, MotionValues>;

/** Transition configuration for tween and spring motion. */
export interface MotionTransition {
  readonly type?: "tween" | "spring";
  readonly duration?: number;
  readonly easing?: string;
  readonly stiffness?: number;
  readonly damping?: number;
  readonly mass?: number;
  readonly delay?: number;
  readonly stagger?: number;
}

/** Declarative props accepted by the built-in {@link Motion} component. */
export interface MotionProps extends Record<string, unknown> {
  readonly as?: string;
  readonly initial?: MotionValues | string | false;
  readonly animate?: MotionValues | string | readonly string[];
  readonly exit?: MotionValues | string;
  readonly variants?: MotionVariants;
  readonly transition?: MotionTransition;
  readonly whileHover?: MotionValues | string;
  readonly whileTap?: MotionValues | string;
  readonly whileFocus?: MotionValues | string;
  readonly whileDrag?: MotionValues | string;
  readonly drag?: boolean | "x" | "y";
  readonly layout?: boolean;
  readonly pathDraw?: MotionPathDraw | string;
  readonly pathFollow?: MotionPathFollow | string;
  readonly pathMorph?: MotionValues | string;
  readonly class?: unknown;
  readonly style?: string;
  readonly children?: unknown;
}

/** Built-in motion component factory recognized by {@link h}. */
export type MotionFactory = (props: MotionProps) => VNode;

const MOTION_KEYS =
  "initial animate exit variants transition whileHover whileTap whileFocus whileDrag drag layout scroll pathDraw pathFollow pathMorph".split(
    " ",
  );
const FORBIDDEN_MOTION_TAGS =
  "base body head html link meta noscript script slot style template title".split(
    " ",
  );
const MOTION_TRANSFORM_KEYS = ["x", "y", "scale", "scaleX", "scaleY", "rotate"];
const SVG_MOTION_TAGS =
  "svg g path circle ellipse line polyline polygon rect text tspan use defs symbol mask pattern marker desc filter switch view metadata".split(
    " ",
  );
const SVG_MOTION_SHAPE_TAGS =
  "path circle ellipse line polyline polygon rect".split(" ");
const SVG_MOTION_ATTRS = [
  "d",
  "cx",
  "cy",
  "r",
  "rx",
  "ry",
  "x",
  "y",
  "x1",
  "y1",
  "x2",
  "y2",
  "width",
  "height",
  "points",
  "viewBox",
  "pathLength",
  "preserveAspectRatio",
  "xmlns",
  "fill",
  "fill-opacity",
  "fill-rule",
  "stroke",
  "stroke-width",
  "stroke-linecap",
  "stroke-linejoin",
  "stroke-miterlimit",
  "stroke-dasharray",
  "stroke-dashoffset",
  "stroke-opacity",
  "vector-effect",
  "clip-path",
  "clip-rule",
  "mask",
  "filter",
  "marker-start",
  "marker-mid",
  "marker-end",
  "role",
  "focusable",
  "tabindex",
];
const SVG_ELEMENT_TAGS = new Set([
  ...SVG_MOTION_TAGS,
  "clippath",
  "lineargradient",
  "radialgradient",
  "stop",
  "foreignobject",
  "animate",
  "animatemotion",
  "animatetransform",
  "set",
]);

/** Whether a tag name is created in the SVG namespace by the patcher. */
export function isSvgTag(tag: string): boolean {
  return SVG_ELEMENT_TAGS.has(tag.toLowerCase());
}

function isForwardedMotionAttr(name: string, svg: boolean): boolean {
  return (
    name === "class" ||
    name === "id" ||
    name === "style" ||
    name === "key" ||
    name.startsWith("data-") ||
    name.startsWith("aria-") ||
    (svg && SVG_MOTION_ATTRS.includes(name))
  );
}

function isMotionValues(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function resolveMotionValues(
  config: Record<string, unknown>,
  key: string,
): Record<string, unknown> | null {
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

function motionNumber(value: unknown): number | null {
  return typeof value === "number" && Number.isFinite(value) ? value : null;
}

function motionStyle(values: Record<string, unknown>): string | null {
  const parts: string[] = [];
  const opacity = motionNumber(values.opacity);

  if (opacity !== null) {
    parts.push(`opacity:${opacity}`);
  }

  const transforms: string[] = [];

  for (const key of MOTION_TRANSFORM_KEYS) {
    const value = motionNumber(values[key]);

    if (value === null) {
      continue;
    }

    const format =
      key === "rotate"
        ? `rotate(${value}deg)`
        : key === "x" || key === "y"
          ? `translate${key.toUpperCase()}(${value}px)`
          : `${key}(${value})`;

    transforms.push(format);
  }

  if (transforms.length > 0) {
    parts.push(`transform:${transforms.join(" ")}`);
  }

  return parts.length > 0 ? parts.join(";") : null;
}

function stableJson(value: unknown): string {
  return sortedJsonValue(value) ?? "null";
}

function sortedJsonValue(value: unknown): string | undefined {
  if (Array.isArray(value)) {
    const items = value.map((item) => sortedJsonValue(item) ?? "null");
    return `[${items.join(",")}]`;
  }

  if (value !== null && typeof value === "object") {
    const record = value as Record<string, unknown>;
    const entries: string[] = [];

    for (const key of Object.keys(record).sort()) {
      const encoded = sortedJsonValue(record[key]);

      if (encoded === undefined) {
        continue;
      }

      entries.push(`${JSON.stringify(key)}:${encoded}`);
    }

    return `{${entries.join(",")}}`;
  }

  return JSON.stringify(value);
}

function motionTag(value: unknown): string {
  if (typeof value !== "string") {
    return "div";
  }

  const tag = value.trim().toLowerCase();

  return /^[a-z][a-z0-9-]*$/.test(tag) && !FORBIDDEN_MOTION_TAGS.includes(tag)
    ? tag
    : "div";
}

function mergeMotionStyle(base: string | null, value: unknown): string | null {
  if (value === null || value === undefined || value === false) {
    return null;
  }

  if (value === true) {
    return "";
  }

  const text = typeof value === "string" ? value : String(value);

  return base ? `${base}; ${text}` : text;
}

function formatMotionNumber(value: number): string {
  return value === 0 ? "0" : String(value);
}

/** Stable FNV-1a 64 hex id matching Rust `motion_style_id`. */
export function motionStyleId(declarations: string): string {
  let hash = 0xcbf29ce484222325n;

  for (let index = 0; index < declarations.length; index += 1) {
    hash ^= BigInt(declarations.charCodeAt(index));
    hash = (hash * 0x100000001b3n) & 0xffffffffffffffffn;
  }

  return hash.toString(16).padStart(16, "0");
}

function isValidMotionPath(path: string): boolean {
  return (
    /^[Mm][MmZzLlHhVvCcSsQqTtAa0-9.,+\-eE \t\n\r\f]*$/.test(path) &&
    /\d/.test(path)
  );
}

function pathRange(
  values: Record<string, unknown> | null,
): { from: number; to: number } | null {
  if (!values) {
    return null;
  }

  const from = values.from === undefined ? 0 : motionNumber(values.from);
  const to = values.to === undefined ? 1 : motionNumber(values.to);

  if (
    from === null ||
    to === null ||
    from < 0 ||
    from > 1 ||
    to < 0 ||
    to > 1
  ) {
    return null;
  }

  return { from, to };
}

function pathFollowRange(
  values: Record<string, unknown> | null,
): { path: string; from: number; to: number } | null {
  if (!values || typeof values.path !== "string") {
    return null;
  }

  const path = values.path.trim();
  const range = pathRange(values);

  if (!isValidMotionPath(path) || range === null) {
    return null;
  }

  return { path, from: range.from, to: range.to };
}

function motionPathPreset(
  config: Record<string, unknown>,
  svgShape: boolean,
): { style: string | null; attrs: Record<string, unknown> } {
  const declarations: string[] = [];
  const attrs: Record<string, unknown> = {};
  const draw = svgShape
    ? pathRange(resolveMotionValues(config, "pathDraw"))
    : null;

  if (draw) {
    declarations.push(
      `--insular-motion-dash-to:${formatMotionNumber(1 - draw.to)}`,
    );
    attrs["data-insular-motion-draw"] = true;
    attrs.pathLength = "1";
    attrs["stroke-dasharray"] = "1";
    attrs["stroke-dashoffset"] = formatMotionNumber(1 - draw.from);
  }

  const follow = pathFollowRange(resolveMotionValues(config, "pathFollow"));

  if (follow) {
    declarations.push(`offset-path:path('${follow.path}')`);
    declarations.push(
      `offset-distance:${formatMotionNumber(follow.from * 100)}%`,
    );
    declarations.push(
      `--insular-motion-path-to:${formatMotionNumber(follow.to * 100)}%`,
    );
    attrs["data-insular-motion-follow"] = true;
  }

  return {
    style: declarations.length > 0 ? declarations.join(";") : null,
    attrs,
  };
}

/** Build the motion element VNode matching server-rendered motion markup. */
export function motionVNode(
  props: Record<string, unknown> | null | undefined,
  children: Child | Child[] = [],
  mode: MotionStyleMode = defaultMotionStyleMode,
): ElementNode {
  const source = props ?? {};
  const config: Record<string, unknown> = {};
  const forwarded: Record<string, unknown> = {};
  const tag = motionTag(source.as);
  const svg = SVG_MOTION_TAGS.includes(tag);

  for (const key of Object.keys(source)) {
    if (key === "as") {
      continue;
    }

    const value = source[key];
    const canonical = key.replace(/[-_]([a-z])/g, (_, letter: string) =>
      letter.toUpperCase(),
    );

    if (MOTION_KEYS.includes(canonical)) {
      if (value !== null && value !== undefined && value !== false) {
        config[canonical] = value;
      }

      continue;
    }

    if (isForwardedMotionAttr(key, svg)) {
      forwarded[key] = value;
    }
  }

  const attrs: Record<string, unknown> = {};

  if (Object.keys(config).length > 0) {
    attrs["data-insular-motion"] = stableJson(config);
  }

  const initial = resolveMotionValues(config, "initial");
  const initialStyle = initial ? motionStyle(initial) : null;
  const pathPreset = motionPathPreset(
    config,
    SVG_MOTION_SHAPE_TAGS.includes(tag),
  );
  let declarations: string | null = initialStyle;

  if (pathPreset.style !== null) {
    declarations = declarations
      ? `${declarations};${pathPreset.style}`
      : pathPreset.style;
  }

  let style: string | null = null;

  if (mode === "inline") {
    style = declarations;
  } else if (declarations !== null) {
    attrs["data-insular-motion-style"] = motionStyleId(declarations);
  }

  if (Object.hasOwn(forwarded, "style")) {
    style = mergeMotionStyle(style, forwarded.style);
    delete forwarded.style;
  }

  if (style !== null) {
    attrs.style = style;
  }

  Object.assign(attrs, forwarded);
  Object.assign(attrs, pathPreset.attrs);

  return h(tag, attrs, children);
}

/** Declarative motion component; use as `<Motion as="div" …>`. */
export function Motion(_props: MotionProps): VNode {
  return null;
}

/** Virtual element node. */
export interface ElementNode {
  readonly kind: "element";
  readonly tag: string;
  readonly props: Record<string, unknown>;
  readonly children: VNode[];
  readonly key?: string | number;
}

/** Component descriptor accepted by {@link h} (as produced by defineComponent). */
export interface ComponentDescriptor<Props = any, State = any> {
  readonly name?: string;
  readonly state?: {
    readonly initial: State;
    readonly variants?: readonly State[];
  };
  readonly transitions?: Record<string, unknown>;
  readonly render: (ctx: {
    readonly props: Props;
    readonly state: State;
  }) => VNode;
}

/** Virtual component node whose view is rendered in place. */
export interface ComponentNode {
  readonly kind: "component";
  readonly component: ComponentDescriptor;
  readonly props: Record<string, unknown>;
  readonly children: VNode[];
  readonly key?: string | number;
  /** Root stamp inherited from an enclosing component that returns this one. */
  readonly stamp?: string;
}

/** Virtual text node. */
export interface TextNode {
  readonly kind: "text";
  readonly value: string;
}

/** Virtual raw-HTML node. */
export interface RawNode {
  readonly kind: "raw";
  readonly html: string;
}

/** Virtual fragment node whose children mount as siblings without a wrapper. */
export interface FragmentNode {
  readonly kind: "fragment";
  readonly children: VNode[];
}

/**
 * Create an element virtual node.
 *
 * @param tag - HTML tag name.
 * @param props - Attributes and event listeners.
 * @param children - Child virtual nodes.
 */
/** A child value accepted by {@link h}. */
export type Child =
  | VNode
  | string
  | number
  | boolean
  | null
  | undefined
  | Child[];

type FragmentFactory = (...children: Child[]) => FragmentNode;

/** Create a fragment virtual node. */
export function fragment(...children: Child[]): FragmentNode {
  return { kind: "fragment", children: normalizeChildren(children) };
}

/**
 * Create an element virtual node.
 *
 * @param tag - HTML tag name.
 * @param props - Attributes and event listeners.
 * @param children - Child virtual nodes.
 */
export function h(
  tag: string,
  props?: Record<string, unknown> | null,
  children?: Child | Child[],
  ...rest: Child[]
): ElementNode;
export function h(
  tag: MotionFactory,
  props?: Record<string, unknown> | null,
  children?: Child | Child[],
  ...rest: Child[]
): ElementNode;
export function h(
  tag: FragmentFactory,
  props?: Record<string, unknown> | null,
  children?: Child | Child[],
  ...rest: Child[]
): FragmentNode;
export function h<Props, State>(
  tag: ComponentDescriptor<Props, State>,
  props?: Record<string, unknown> | null,
  children?: Child | Child[],
  ...rest: Child[]
): ComponentNode;
export function h(
  tag: string | FragmentFactory | ComponentDescriptor | MotionFactory,
  props: Record<string, unknown> | null = {},
  children: Child | Child[] = [],
  ...rest: Child[]
): ElementNode | FragmentNode | ComponentNode {
  props ??= {};
  const merged = rest.length > 0 ? [children, ...rest] : children;

  if (typeof tag !== "string") {
    if (isComponentDescriptor(tag)) {
      return {
        kind: "component",
        component: tag,
        props: normalizeProps(props),
        children: normalizeChildren(merged),
        key: props.key as string | number | undefined,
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
    props: canonicalizeElementProps(normalizeProps(props)),
    children: normalizeChildren(merged),
    key: props.key as string | number | undefined,
  };
}

export declare namespace h {
  export const fragment: FragmentFactory;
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
export function normalizeClass(value: unknown): string | boolean | null {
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

  const names: string[] = [];
  collectClassNames(value, names);

  return names.join(" ");
}

function collectClassNames(value: unknown, names: string[]): void {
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

function isPlainObject(value: unknown): value is Record<string, unknown> {
  return value !== null && typeof value === "object" && !Array.isArray(value);
}

function normalizeProps(
  props: Record<string, unknown>,
): Record<string, unknown> {
  const hasClassObject =
    typeof props.class === "object" && props.class !== null;
  const hasSalt = Boolean(props.salt && typeof props.salt === "object");
  const hasBridge = Boolean(props.bridge && typeof props.bridge === "object");

  if (!hasClassObject && !hasSalt && !hasBridge) {
    return props;
  }

  const next: Record<string, unknown> = { ...props };

  if (hasClassObject) {
    next.class = normalizeClass(next.class);
  }

  if (next.salt && typeof next.salt === "object") {
    const salt = next.salt as Record<string, unknown>;

    for (const [event, action] of Object.entries(salt)) {
      const spec =
        typeof action === "string"
          ? { a: [action] }
          : action && typeof action === "object"
            ? {
                a: [
                  (action as { click?: string }).click,
                  (action as { arg?: unknown }).arg ?? {},
                ],
              }
            : null;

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
export function text(value: unknown): TextNode {
  return { kind: "text", value: stringify(value) };
}

/**
 * Create a raw-HTML virtual node.
 *
 * @param html - HTML string rendered without escaping.
 */
export function raw(html: unknown): RawNode {
  return { kind: "raw", html: String(html ?? "") };
}

/** Expand nested fragments into concrete virtual nodes. */
export function flatten(nodes: VNode[]): VNode[] {
  return nodes.flatMap((node) =>
    node == null
      ? []
      : node.kind === "fragment"
        ? flatten(node.children)
        : [node],
  );
}

function isComponentDescriptor(value: unknown): value is ComponentDescriptor {
  if (typeof value === "function") {
    return typeof (value as { render?: unknown }).render === "function";
  }

  return (
    typeof value === "object" &&
    value !== null &&
    typeof (value as { render?: unknown }).render === "function"
  );
}

function canonicalizeElementProps(
  props: Record<string, unknown>,
): Record<string, unknown> {
  let next: Record<string, unknown> | null = null;

  for (const key of Object.keys(props)) {
    if (key === "key") {
      continue;
    }

    const value = props[key];

    if (value === null || typeof value !== "object") {
      continue;
    }

    if (next === null) {
      next = { ...props };
    }

    next[key] = stableJson(value);
  }

  return next ?? props;
}

function normalizeChildren(children: Child | Child[]): VNode[] {
  if (children == null || children === false) {
    return [];
  }

  if (!Array.isArray(children)) {
    return [toVNode(children)];
  }

  const result: VNode[] = [];

  for (const child of children) {
    if (child == null || child === false) {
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

function toVNode(child: Exclude<Child, null | undefined | Child[]>): VNode {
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
export function concat(...values: unknown[]): string {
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
export function attrValue(value: unknown): string | boolean | null {
  if (value === true) {
    return true;
  }

  if (value === false || value == null) {
    return null;
  }

  return stringify(value);
}

function stringify(value: unknown): string {
  if (value == null) {
    return "";
  }

  if (typeof value === "string") {
    return value;
  }

  if (typeof value === "number" || typeof value === "boolean") {
    return String(value);
  }

  return stableJson(value);
}
