/**
 * Diff and patch a real DOM tree against a virtual tree.
 *
 * @module
 */

import type {
  ComponentDescriptor,
  ComponentNode,
  ElementNode,
  FragmentNode,
  VNode,
} from "./vdom.ts";
import { attrValue, flatten, isSvgTag, normalizeClass } from "./vdom.ts";

const SVG_NAMESPACE = "http://www.w3.org/2000/svg";

interface ComponentInstance {
  component: ComponentDescriptor;
  state: unknown;
  view: VNode;
}

const componentInstances = new WeakMap<ComponentNode, ComponentInstance>();

/** Snapshot of the focused element and text selection before a patch. */
export interface FocusSnapshot {
  focusKey: string | null;
  id: string | null;
  selectionStart: number | null;
  selectionEnd: number | null;
}

/**
 * Create a real DOM node from a virtual node.
 *
 * @param vnode - Virtual node to materialize.
 * @param doc - Document to use for creation.
 */
export function create(vnode: VNode, doc: Document = document): Node | null {
  return createNode(vnode, doc, false);
}

function createNode(vnode: VNode, doc: Document, svg: boolean): Node | null {
  if (vnode == null) {
    return null;
  }

  if (vnode.kind === "fragment") {
    const fragment = doc.createDocumentFragment();

    for (const child of vnode.children) {
      const node = createNode(child, doc, svg);

      if (node) {
        fragment.appendChild(node);
      }
    }

    return fragment;
  }

  if (vnode.kind === "component") {
    return createComponent(vnode, doc);
  }

  if (vnode.kind === "text") {
    return doc.createTextNode(vnode.value);
  }

  if (vnode.kind === "raw") {
    const wrapper = doc.createElement("span");
    wrapper.innerHTML = vnode.html;

    return wrapper;
  }

  const childSvg = svg || isSvgTag(vnode.tag);
  const el = childSvg
    ? doc.createElementNS(SVG_NAMESPACE, vnode.tag)
    : doc.createElement(vnode.tag);

  applyProps(el, vnode.props);

  for (const child of vnode.children) {
    const node = createNode(child, doc, childSvg);

    if (node) {
      el.appendChild(node);
    }
  }

  return el;
}

/**
 * Capture focus and text selection for restoration around a patch.
 */
export function captureFocus(doc: Document = document): FocusSnapshot | null {
  const active = doc.activeElement as HTMLElement | null;

  if (!active || active === doc.body || active === doc.documentElement) {
    return null;
  }

  const field = active as HTMLInputElement;
  let selectionStart: number | null = null;
  let selectionEnd: number | null = null;

  try {
    if (typeof field.selectionStart === "number") {
      selectionStart = field.selectionStart;
    }
    if (typeof field.selectionEnd === "number") {
      selectionEnd = field.selectionEnd;
    }
  } catch {
    selectionStart = null;
    selectionEnd = null;
  }

  return {
    focusKey: active.getAttribute("data-focus-key"),
    id: active.getAttribute("id"),
    selectionStart,
    selectionEnd,
  };
}

/**
 * Restore focus and selection captured before a patch.
 */
export function restoreFocus(
  doc: Document = document,
  snapshot: FocusSnapshot | null = null,
): void {
  if (!snapshot) {
    return;
  }

  let target: Element | null = null;

  if (snapshot.focusKey != null) {
    const candidates = Array.from(doc.querySelectorAll("[data-focus-key]"));

    target =
      candidates.find(
        (element) =>
          element.getAttribute("data-focus-key") === snapshot.focusKey,
      ) ?? null;
  }

  if (!target && snapshot.id != null) {
    const byId =
      typeof doc.getElementById === "function"
        ? doc.getElementById(snapshot.id)
        : null;

    if (byId) {
      target = byId;
    } else {
      const candidates = Array.from(doc.querySelectorAll("[id]"));

      target =
        candidates.find(
          (element) => element.getAttribute("id") === snapshot.id,
        ) ?? null;
    }
  }

  if (!target) {
    return;
  }

  const active = doc.activeElement as HTMLElement | null;

  if (active !== target) {
    (target as HTMLElement).focus?.();
  }

  if (snapshot.selectionStart != null && snapshot.selectionEnd != null) {
    const field = target as unknown as {
      selectionStart?: number | null;
      selectionEnd?: number | null;
      setSelectionRange?: (start: number, end: number) => void;
    };

    try {
      if (typeof field.setSelectionRange === "function") {
        field.setSelectionRange(snapshot.selectionStart, snapshot.selectionEnd);
      } else {
        field.selectionStart = snapshot.selectionStart;
        field.selectionEnd = snapshot.selectionEnd;
      }
    } catch {
      // Inputs that do not support text selection reject these properties.
    }
  }
}

/**
 * Patch an existing DOM node so it matches a new virtual node.
 *
 * Focus and selection are captured before patching and restored afterwards so
 * keyed moves and in-place updates do not drop the caret.
 *
 * @param node - Existing DOM node.
 * @param newVNode - Desired virtual node.
 * @param oldVNode - Previous virtual node.
 * @param doc - Document to use for creation.
 */
export function patch(
  node: Node,
  newVNode: VNode,
  oldVNode: VNode,
  doc: Document = document,
): Node | null {
  const focus = captureFocus(doc);
  const result = patchNode(node, newVNode, oldVNode, doc);

  restoreFocus(doc, focus);

  return result;
}

function patchNode(
  node: Node,
  newVNode: VNode,
  oldVNode: VNode,
  doc: Document,
): Node | null {
  if (newVNode == null) {
    destroyVNode(oldVNode);
    removeNode(node);

    return null;
  }

  if (oldVNode == null || !sameVNode(oldVNode, newVNode)) {
    destroyVNode(oldVNode);
    const newNode = create(newVNode, doc);

    if (newNode) {
      replaceNode(node, newNode);
    } else {
      removeNode(node);
    }

    return newNode;
  }

  if (newVNode.kind === "text" || newVNode.kind === "raw") {
    return node;
  }

  if (newVNode.kind === "component" && oldVNode.kind === "component") {
    return patchComponent(node, newVNode, oldVNode, doc);
  }

  patchElement(
    node as Element,
    newVNode as ElementNode,
    oldVNode as ElementNode,
    doc,
  );

  return node;
}

function isForwardedName(name: string): boolean {
  return (
    name === "class" ||
    name === "id" ||
    name === "style" ||
    name.startsWith("data-") ||
    name.startsWith("aria-")
  );
}

function splitComponentProps(props: Record<string, unknown>): {
  forwarded: Record<string, unknown>;
  own: Record<string, unknown>;
} {
  const forwarded: Record<string, unknown> = {};
  const own: Record<string, unknown> = {};

  for (const key of Object.keys(props)) {
    if (key === "key") {
      continue;
    }

    if (isForwardedName(key)) {
      forwarded[key] = props[key];
    } else {
      own[key] = props[key];
    }
  }

  return { forwarded, own };
}

function seedComponentState(
  component: ComponentDescriptor,
  props: Record<string, unknown>,
): { props: Record<string, unknown>; state: unknown } {
  const spec = component.state;

  if (!spec) {
    return { props, state: null };
  }

  if (!Object.hasOwn(props, "state")) {
    return { props, state: spec.initial };
  }

  const { state: seeded, ...rest } = props;

  return {
    props: rest,
    state: seeded === undefined ? spec.initial : seeded,
  };
}

function mergeForwardedProps(
  base: Record<string, unknown>,
  name: string | undefined,
  forwarded: Record<string, unknown>,
): Record<string, unknown> {
  const next: Record<string, unknown> = { ...base };

  for (const [key, raw] of Object.entries(forwarded)) {
    if (key === "class") {
      mergeForwardedClass(next, raw);
      continue;
    }

    if (key === "style") {
      mergeForwardedStyle(next, raw);
      continue;
    }

    if (raw === false || raw == null) {
      delete next[key];
      continue;
    }

    next[key] = raw;
  }

  if (name) {
    next["data-insular-component"] = name;
  }

  return next;
}

function mergeForwardedToComponent(
  props: Record<string, unknown>,
  forwarded: Record<string, unknown>,
): Record<string, unknown> {
  const next: Record<string, unknown> = { ...props };

  for (const [key, raw] of Object.entries(forwarded)) {
    const merge =
      key === "class"
        ? mergeForwardedClass
        : key === "style"
          ? mergeForwardedStyle
          : null;

    if (merge && raw !== false && raw != null) {
      merge(next, raw);
      continue;
    }

    next[key] = raw;
  }

  return next;
}

function mergeForwardedClass(
  target: Record<string, unknown>,
  raw: unknown,
): void {
  const incoming = normalizeClass(raw);

  if (incoming === null) {
    delete target.class;
    return;
  }

  if (incoming === true) {
    target.class = true;
    return;
  }

  const existing = target.class;
  target.class =
    typeof existing === "string" && existing.length > 0
      ? `${existing} ${incoming}`
      : incoming;
}

function mergeForwardedStyle(
  target: Record<string, unknown>,
  raw: unknown,
): void {
  if (raw === false || raw == null) {
    delete target.style;
    return;
  }

  if (raw === true || typeof raw !== "string") {
    target.style = raw;
    return;
  }

  const existing = target.style;
  target.style =
    typeof existing === "string" && existing.length > 0
      ? `${existing}; ${raw}`
      : raw;
}

function applyComponentRoot(
  view: VNode,
  component: ComponentDescriptor,
  forwarded: Record<string, unknown>,
  inherited?: string,
): VNode {
  if (view == null) {
    return view;
  }

  const stamp = inherited ?? component.name;

  if (view.kind === "fragment") {
    const next: FragmentNode = {
      kind: "fragment",
      children: view.children.map((child) =>
        applyComponentRoot(child, component, forwarded, stamp),
      ),
    };

    return next;
  }

  if (view.kind === "component") {
    return {
      ...view,
      props: mergeForwardedToComponent(view.props, forwarded),
      stamp,
    };
  }

  if (view.kind !== "element") {
    return view;
  }

  return {
    ...view,
    props: mergeForwardedProps(view.props, stamp, forwarded),
  };
}

function createInstance(vnode: ComponentNode): ComponentInstance {
  const { forwarded, own } = splitComponentProps(vnode.props);
  const seeded = seedComponentState(vnode.component, own);
  const rendered = vnode.component.render({
    props: seeded.props,
    state: seeded.state,
  });

  return {
    component: vnode.component,
    state: seeded.state,
    view: applyComponentRoot(rendered, vnode.component, forwarded, vnode.stamp),
  };
}

function createComponent(vnode: ComponentNode, doc: Document): Node | null {
  const instance = createInstance(vnode);

  componentInstances.set(vnode, instance);

  return create(instance.view, doc);
}

function patchComponent(
  node: Node,
  newVNode: ComponentNode,
  oldVNode: ComponentNode,
  doc: Document,
): Node | null {
  let instance = componentInstances.get(oldVNode);

  if (!instance) {
    instance = createInstance(oldVNode);
  } else {
    componentInstances.delete(oldVNode);
  }

  const oldView = instance.view;
  const { forwarded, own } = splitComponentProps(newVNode.props);
  const seeded = seedComponentState(newVNode.component, own);
  const rendered = newVNode.component.render({
    props: seeded.props,
    state: instance.state,
  });
  const newView = applyComponentRoot(
    rendered,
    newVNode.component,
    forwarded,
    newVNode.stamp,
  );
  const result = patchNode(node, newView, oldView, doc);

  instance.component = newVNode.component;
  instance.view = newView;
  componentInstances.set(newVNode, instance);

  return result;
}

function destroyVNode(vnode: VNode): void {
  if (vnode == null) {
    return;
  }

  if (vnode.kind === "component") {
    const instance = componentInstances.get(vnode);

    if (!instance) {
      return;
    }

    componentInstances.delete(vnode);
    destroyVNode(instance.view);
    return;
  }

  if (vnode.kind === "fragment" || vnode.kind === "element") {
    for (const child of vnode.children) {
      destroyVNode(child);
    }
  }
}

type MotionExitHook = (el: Element) => boolean;

const exitingNodes = new WeakSet<Node>();

function isExitingNode(node: Node): boolean {
  return exitingNodes.has(node);
}

function startExitHook(node: Node): boolean {
  if (node.nodeType !== 1) {
    return false;
  }

  const hook = (
    globalThis as unknown as { __insularMotionExit?: MotionExitHook }
  ).__insularMotionExit;

  if (typeof hook !== "function") {
    return false;
  }

  let handled = false;

  try {
    handled = hook(node as Element) === true;
  } catch {
    handled = false;
  }

  if (handled) {
    exitingNodes.add(node);
  }

  return handled;
}

function removeNode(node: Node): void {
  if (startExitHook(node)) {
    return;
  }

  removeImmediately(node);
}

function removeImmediately(node: Node): void {
  if (node.parentNode) {
    node.parentNode.removeChild(node);
  }
}

function liveChildAt(
  parent: Element,
  index: number,
  bounds?: PatchBounds,
): Node | null {
  let seen = 0;

  for (const child of siblingNodes(parent, bounds)) {
    if (isExitingNode(child)) {
      continue;
    }

    if (seen === index) {
      return child;
    }

    seen += 1;
  }

  return bounds?.end ?? null;
}

function replaceNode(oldNode: Node, newNode: Node): void {
  if (oldNode.parentNode) {
    oldNode.parentNode.replaceChild(newNode, oldNode);
  }
}

function sameVNode(a: VNode, b: VNode): boolean {
  if (a === b && a?.kind !== "fragment") {
    return true;
  }

  if (!a || !b) {
    return false;
  }

  if (a.kind !== b.kind) {
    return false;
  }

  if (a.kind === "element" && b.kind === "element") {
    return a.tag === b.tag && a.key === b.key;
  }

  if (a.kind === "component" && b.kind === "component") {
    return a.component === b.component && a.key === b.key;
  }

  if (a.kind === "text" && b.kind === "text") {
    return a.value === b.value;
  }

  if (a.kind === "raw" && b.kind === "raw") {
    return a.html === b.html;
  }

  return false;
}

function patchElement(
  el: Element,
  newVNode: ElementNode,
  oldVNode: ElementNode,
  doc: Document,
): void {
  patchProps(el, newVNode.props, oldVNode.props);
  patchChildren(el, newVNode.children, oldVNode.children, doc);
}

function applyProps(el: Element, props: Record<string, unknown>): void {
  for (const key in props) {
    setProp(el, key, props[key]);
  }
}

function patchProps(
  el: Element,
  newProps: Record<string, unknown>,
  oldProps: Record<string, unknown>,
): void {
  for (const key in oldProps) {
    if (!(key in newProps)) {
      unsetProp(el, key, oldProps[key]);
    }
  }

  for (const key in newProps) {
    const newValue = newProps[key];
    const oldValue = oldProps[key];

    if (newValue !== oldValue) {
      setProp(el, key, newValue, oldValue);
    }
  }
}

function setProp(
  el: Element,
  key: string,
  value: unknown,
  oldValue?: unknown,
): void {
  if (key === "key") {
    return;
  }

  if (key === "value" || key === "checked") {
    const control = el as unknown as { value?: unknown; checked?: unknown };

    if (key === "value" && "value" in control) {
      const next = value == null ? "" : String(value);

      if (control.value !== next) {
        control.value = next;
      }

      return;
    }

    if (key === "checked" && "checked" in control) {
      control.checked = Boolean(value);

      return;
    }
  }

  if (key.startsWith("on")) {
    const event = key.slice(2).toLowerCase();

    if (typeof oldValue === "function") {
      el.removeEventListener(event, oldValue as EventListener);
    }

    if (typeof value === "function") {
      el.addEventListener(event, value as EventListener);

      return;
    }

    if (value == null || value === false) {
      el.removeAttribute(key);

      return;
    }
  }

  if (value === true) {
    el.setAttribute(key, "");

    return;
  }

  if (value === false || value == null) {
    el.removeAttribute(key);

    return;
  }

  const serialized = attrValue(value);
  el.setAttribute(key, typeof serialized === "string" ? serialized : "");
}

function unsetProp(el: Element, key: string, value: unknown): void {
  if (key === "key") {
    return;
  }

  if (key === "value" || key === "checked") {
    const control = el as unknown as { value?: unknown; checked?: unknown };

    if (key === "value" && "value" in control) {
      control.value = "";

      return;
    }

    if (key === "checked" && "checked" in control) {
      control.checked = false;

      return;
    }
  }

  if (key.startsWith("on") && typeof value === "function") {
    const event = key.slice(2).toLowerCase();
    el.removeEventListener(event, value as EventListener);

    return;
  }

  el.removeAttribute(key);
}

interface OldEntry {
  vnode: VNode;
  node: Node;
}

/** Optional sibling range bounds for range islands (comment markers). */
export interface PatchBounds {
  readonly start: Node | null;
  readonly end: Node | null;
}

function siblingNodes(parent: Element, bounds?: PatchBounds): Node[] {
  const nodes = Array.from(parent.childNodes) as Node[];

  if (!bounds) {
    return nodes;
  }

  const startIndex = bounds.start ? nodes.indexOf(bounds.start) : -1;
  const endIndex = bounds.end ? nodes.indexOf(bounds.end) : nodes.length;

  if (endIndex < 0) {
    return [];
  }

  return nodes.slice(startIndex + 1, endIndex);
}

export function patchChildren(
  parent: Element,
  newChildren: VNode[],
  oldChildren: VNode[],
  doc: Document,
  bounds?: PatchBounds,
): void {
  newChildren = flatten(newChildren);
  oldChildren = flatten(oldChildren);
  const oldNodes = siblingNodes(parent, bounds).filter(
    (node) => !isExitingNode(node),
  );
  const keyed = new Map<string | number, OldEntry>();
  const unkeyed: OldEntry[] = [];
  const nodeVNodes = new Map<Node, VNode>();
  let oldIndex = 0;

  for (const vnode of oldChildren) {
    while (
      oldNodes[oldIndex] &&
      isServerWhitespaceTrivia(oldNodes[oldIndex], vnode)
    ) {
      oldIndex += 1;
    }

    const node = oldNodes[oldIndex];

    oldIndex += 1;

    if (!node || !vnode) {
      continue;
    }

    const entry = { vnode, node };

    nodeVNodes.set(node, vnode);

    if (isKeyedVNode(vnode)) {
      keyed.set(vnode.key, entry);
    } else {
      unkeyed.push(entry);
    }
  }

  const matched = new Set<Node>();
  let unkeyedIndex = 0;
  let cursor = 0;

  for (const newVNode of newChildren) {
    let entry: OldEntry | undefined;

    if (isKeyedVNode(newVNode)) {
      entry = keyed.get(newVNode.key as string | number);
      keyed.delete(newVNode.key as string | number);
    } else {
      const candidate = unkeyed[unkeyedIndex];

      if (candidate && sameVNode(candidate.vnode, newVNode)) {
        entry = candidate;
        unkeyedIndex++;
      } else if (newVNode && newVNode.kind === "text") {
        const textCandidate = unkeyed.find(
          (item) => !matched.has(item.node) && item.vnode?.kind === "text",
        );

        if (textCandidate) {
          entry = textCandidate;
        }
      }
    }

    let node: Node | null;

    if (entry) {
      matched.add(entry.node);
      node = patchNode(entry.node, newVNode, entry.vnode, doc);
    } else {
      node = create(newVNode, doc);
    }

    if (!node) {
      continue;
    }

    const reference = liveChildAt(parent, cursor, bounds);

    if (reference !== node) {
      parent.insertBefore(node, reference);
    }

    cursor++;
  }

  for (const node of oldNodes) {
    if (!matched.has(node) && node.parentNode === parent) {
      removeNode(node);
      destroyVNode(nodeVNodes.get(node) ?? null);
    }
  }
}

function isServerWhitespaceTrivia(node: Node, vnode: VNode): boolean {
  if (vnode == null || vnode.kind === "text" || vnode.kind === "raw") {
    return false;
  }

  const text = node.textContent;

  return node.nodeType === 3 && text !== null && text.trim().length === 0;
}

function isKeyedVNode(
  vnode: VNode | undefined,
): vnode is (ElementNode | ComponentNode) & { readonly key: string | number } {
  if (!vnode || vnode.kind === "text" || vnode.kind === "raw") {
    return false;
  }

  return (
    (vnode.kind === "element" || vnode.kind === "component") &&
    vnode.key != null
  );
}
