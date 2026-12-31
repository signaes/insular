import { flatten, normalizeClass } from "./vdom.js";
const componentInstances = new WeakMap();
/**
* Create a real DOM node from a virtual node.
*
* @param vnode - Virtual node to materialize.
* @param doc - Document to use for creation.
*/
export function create(vnode, doc = document) {
  if (vnode == null) {
    return null;
  }
  if (vnode.kind === "fragment") {
    const fragment = doc.createDocumentFragment();
    for (const child of vnode.children) {
      const node = create(child, doc);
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
  const el = doc.createElement(vnode.tag);
  applyProps(el, vnode.props);
  for (const child of vnode.children) {
    const node = create(child, doc);
    if (node) {
      el.appendChild(node);
    }
  }
  return el;
}
/**
* Capture focus and text selection for restoration around a patch.
*/
export function captureFocus(doc = document) {
  const active = doc.activeElement;
  if (!active || active === doc.body || active === doc.documentElement) {
    return null;
  }
  const field = active;
  let selectionStart = null;
  let selectionEnd = null;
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
    selectionEnd
  };
}
/**
* Restore focus and selection captured before a patch.
*/
export function restoreFocus(doc = document, snapshot = null) {
  if (!snapshot) {
    return;
  }
  let target = null;
  if (snapshot.focusKey != null) {
    const candidates = Array.from(doc.querySelectorAll("[data-focus-key]"));
    target = candidates.find((element) => element.getAttribute("data-focus-key") === snapshot.focusKey) ?? null;
  }
  if (!target && snapshot.id != null) {
    const byId = typeof doc.getElementById === "function" ? doc.getElementById(snapshot.id) : null;
    if (byId) {
      target = byId;
    } else {
      const candidates = Array.from(doc.querySelectorAll("[id]"));
      target = candidates.find((element) => element.getAttribute("id") === snapshot.id) ?? null;
    }
  }
  if (!target) {
    return;
  }
  const active = doc.activeElement;
  if (active !== target) {
    target.focus?.();
  }
  if (snapshot.selectionStart != null && snapshot.selectionEnd != null) {
    const field = target;
    try {
      if (typeof field.setSelectionRange === "function") {
        field.setSelectionRange(snapshot.selectionStart, snapshot.selectionEnd);
      } else {
        field.selectionStart = snapshot.selectionStart;
        field.selectionEnd = snapshot.selectionEnd;
      }
    } catch {}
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
export function patch(node, newVNode, oldVNode, doc = document) {
  const focus = captureFocus(doc);
  const result = patchNode(node, newVNode, oldVNode, doc);
  restoreFocus(doc, focus);
  return result;
}
function patchNode(node, newVNode, oldVNode, doc) {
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
  patchElement(node, newVNode, oldVNode, doc);
  return node;
}
function isForwardedName(name) {
  return name === "class" || name === "id" || name === "style" || name.startsWith("data-") || name.startsWith("aria-");
}
function splitComponentProps(props) {
  const forwarded = {};
  const own = {};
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
  return {
    forwarded,
    own
  };
}
function seedComponentState(component, props) {
  const spec = component.state;
  if (!spec) {
    return {
      props,
      state: null
    };
  }
  if (!Object.hasOwn(props, "state")) {
    return {
      props,
      state: spec.initial
    };
  }
  const { state: seeded,...rest } = props;
  return {
    props: rest,
    state: seeded === undefined ? spec.initial : seeded
  };
}
function mergeForwardedProps(base, name, forwarded) {
  const next = { ...base };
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
function mergeForwardedClass(target, raw) {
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
  target.class = typeof existing === "string" && existing.length > 0 ? `${existing} ${incoming}` : incoming;
}
function mergeForwardedStyle(target, raw) {
  if (raw === false || raw == null) {
    delete target.style;
    return;
  }
  if (raw === true || typeof raw !== "string") {
    target.style = raw;
    return;
  }
  const existing = target.style;
  target.style = typeof existing === "string" && existing.length > 0 ? `${existing}; ${raw}` : raw;
}
function applyComponentRoot(view, component, forwarded) {
  if (view == null) {
    return view;
  }
  if (view.kind === "fragment") {
    const next = {
      kind: "fragment",
      children: view.children.map((child) => applyComponentRoot(child, component, forwarded))
    };
    return next;
  }
  if (view.kind !== "element") {
    return view;
  }
  return {
    ...view,
    props: mergeForwardedProps(view.props, component.name, forwarded)
  };
}
function createInstance(vnode) {
  const { forwarded, own } = splitComponentProps(vnode.props);
  const seeded = seedComponentState(vnode.component, own);
  const rendered = vnode.component.render({
    props: seeded.props,
    state: seeded.state
  });
  return {
    component: vnode.component,
    state: seeded.state,
    view: applyComponentRoot(rendered, vnode.component, forwarded)
  };
}
function createComponent(vnode, doc) {
  const instance = createInstance(vnode);
  componentInstances.set(vnode, instance);
  return create(instance.view, doc);
}
function patchComponent(node, newVNode, oldVNode, doc) {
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
    state: instance.state
  });
  const newView = applyComponentRoot(rendered, newVNode.component, forwarded);
  const result = patchNode(node, newView, oldView, doc);
  instance.component = newVNode.component;
  instance.view = newView;
  componentInstances.set(newVNode, instance);
  return result;
}
function destroyVNode(vnode) {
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
function isExitingNode(node) {
  const element = node;
  return typeof element.hasAttribute === "function" && element.hasAttribute("data-insular-motion-exiting");
}
function startMotionExit(node) {
  if (node.nodeType !== 1) {
    return false;
  }
  const element = node;
  const hasAttribute = element.hasAttribute;
  if (typeof hasAttribute !== "function" || !element.hasAttribute("data-insular-motion")) {
    return false;
  }
  const hook = globalThis.__insularMotionExit;
  if (typeof hook !== "function") {
    return false;
  }
  let handled = false;
  try {
    handled = hook(element) === true;
  } catch {
    handled = false;
  }
  if (handled) {
    element.setAttribute("data-insular-motion-exiting", "");
  }
  return handled;
}
function removeNode(node) {
  if (startMotionExit(node)) {
    return;
  }
  removeImmediately(node);
}
function removeImmediately(node) {
  if (node.parentNode) {
    node.parentNode.removeChild(node);
  }
}
function liveChildAt(parent, index, bounds) {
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
function replaceNode(oldNode, newNode) {
  if (oldNode.parentNode) {
    oldNode.parentNode.replaceChild(newNode, oldNode);
  }
}
function sameVNode(a, b) {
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
    const sameComponent = a.component === b.component || a.component.name !== undefined && a.component.name === b.component.name;
    return sameComponent && a.key === b.key;
  }
  if (a.kind === "text" && b.kind === "text") {
    return a.value === b.value;
  }
  if (a.kind === "raw" && b.kind === "raw") {
    return a.html === b.html;
  }
  return false;
}
function patchElement(el, newVNode, oldVNode, doc) {
  patchProps(el, newVNode.props, oldVNode.props);
  patchChildren(el, newVNode.children, oldVNode.children, doc);
}
function applyProps(el, props) {
  for (const key in props) {
    setProp(el, key, props[key]);
  }
}
function patchProps(el, newProps, oldProps) {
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
function setProp(el, key, value, oldValue) {
  if (key === "key") {
    return;
  }
  if (key === "value" || key === "checked") {
    const control = el;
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
      el.removeEventListener(event, oldValue);
    }
    if (typeof value === "function") {
      el.addEventListener(event, value);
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
  el.setAttribute(key, String(value));
}
function unsetProp(el, key, value) {
  if (key === "key") {
    return;
  }
  if (key === "value" || key === "checked") {
    const control = el;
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
    el.removeEventListener(event, value);
    return;
  }
  el.removeAttribute(key);
}
function siblingNodes(parent, bounds) {
  const nodes = Array.from(parent.childNodes);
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
export function patchChildren(parent, newChildren, oldChildren, doc, bounds) {
  newChildren = flatten(newChildren);
  oldChildren = flatten(oldChildren);
  const oldNodes = siblingNodes(parent, bounds).filter((node) => !isExitingNode(node));
  const keyed = new Map();
  const unkeyed = [];
  const nodeVNodes = new Map();
  let oldIndex = 0;
  for (const vnode of oldChildren) {
    while (oldNodes[oldIndex] && isServerWhitespaceTrivia(oldNodes[oldIndex], vnode)) {
      oldIndex += 1;
    }
    const node = oldNodes[oldIndex];
    oldIndex += 1;
    if (!node || !vnode) {
      continue;
    }
    const entry = {
      vnode,
      node
    };
    nodeVNodes.set(node, vnode);
    if (isKeyedVNode(vnode)) {
      keyed.set(vnode.key, entry);
    } else {
      unkeyed.push(entry);
    }
  }
  const matched = new Set();
  let unkeyedIndex = 0;
  let cursor = 0;
  for (const newVNode of newChildren) {
    let entry;
    if (isKeyedVNode(newVNode)) {
      entry = keyed.get(newVNode.key);
      keyed.delete(newVNode.key);
    } else {
      const candidate = unkeyed[unkeyedIndex];
      if (candidate && sameVNode(candidate.vnode, newVNode)) {
        entry = candidate;
        unkeyedIndex++;
      } else if (newVNode && newVNode.kind === "text") {
        const textCandidate = unkeyed.find((item) => !matched.has(item.node) && item.vnode?.kind === "text");
        if (textCandidate) {
          entry = textCandidate;
        }
      }
    }
    let node;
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
function isServerWhitespaceTrivia(node, vnode) {
  if (vnode == null || vnode.kind === "text" || vnode.kind === "raw") {
    return false;
  }
  const text = node.textContent;
  return node.nodeType === 3 && text !== null && text.trim().length === 0;
}
function isKeyedVNode(vnode) {
  if (!vnode || vnode.kind === "text" || vnode.kind === "raw") {
    return false;
  }
  return (vnode.kind === "element" || vnode.kind === "component") && vnode.key != null;
}
