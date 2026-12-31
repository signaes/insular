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
  tag: string | FragmentFactory | ComponentDescriptor,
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

    return fragment(merged);
  }

  return {
    kind: "element",
    tag,
    props: normalizeProps(props),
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

function normalizeChildren(children: Child | Child[]): VNode[] {
  if (children == null) {
    return [];
  }

  if (!Array.isArray(children)) {
    return [toVNode(children)];
  }

  const result: VNode[] = [];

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

  return JSON.stringify(value);
}
