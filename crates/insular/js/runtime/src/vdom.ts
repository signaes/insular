/**
 * Virtual DOM types and constructors.
 *
 * @module
 */

/** A virtual node: an element, a text node, raw HTML, or nothing. */
export type VNode = ElementNode | TextNode | RawNode | null;

/** Virtual element node. */
export interface ElementNode {
  readonly kind: "element";
  readonly tag: string;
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

export function h(
  tag: string,
  props: Record<string, unknown> = {},
  children: Child | Child[] = [],
  ...rest: Child[]
): ElementNode {
  const normalizedProps = normalizeProps(props);
  const merged = rest.length > 0 ? [children, ...rest] : children;

  return {
    kind: "element",
    tag,
    props: normalizedProps,
    children: normalizeChildren(merged),
    key: props.key as string | number | undefined,
  };
}

function normalizeProps(
  props: Record<string, unknown>,
): Record<string, unknown> {
  const hasClassArray = Array.isArray(props.class);
  const hasSalt = Boolean(props.salt && typeof props.salt === "object");
  const hasBridge = Boolean(props.bridge && typeof props.bridge === "object");

  if (!hasClassArray && !hasSalt && !hasBridge) {
    return props;
  }

  const next: Record<string, unknown> = { ...props };

  if (Array.isArray(next.class)) {
    next.class = next.class.filter(Boolean).join(" ");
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
