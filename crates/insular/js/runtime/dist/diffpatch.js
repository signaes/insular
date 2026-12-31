import { flatten } from "./vdom.js";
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
    removeNode(node);
    return null;
  }
  if (oldVNode == null || !sameVNode(oldVNode, newVNode)) {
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
  patchElement(node, newVNode, oldVNode, doc);
  return node;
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
function liveChildAt(parent, index) {
  let seen = 0;
  for (const child of Array.from(parent.childNodes)) {
    if (isExitingNode(child)) {
      continue;
    }
    if (seen === index) {
      return child;
    }
    seen += 1;
  }
  return null;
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
export function patchChildren(parent, newChildren, oldChildren, doc) {
  newChildren = flatten(newChildren);
  oldChildren = flatten(oldChildren);
  const oldNodes = Array.from(parent.childNodes).filter((node) => !isExitingNode(node));
  const keyed = new Map();
  const unkeyed = [];
  oldChildren.forEach((vnode, index) => {
    const node = oldNodes[index];
    if (!node || !vnode) {
      return;
    }
    const entry = {
      vnode,
      node
    };
    if (vnode.kind === "element" && vnode.key != null) {
      keyed.set(vnode.key, entry);
    } else {
      unkeyed.push(entry);
    }
  });
  const matched = new Set();
  let unkeyedIndex = 0;
  let cursor = 0;
  for (const newVNode of newChildren) {
    let entry;
    if (newVNode && newVNode.kind === "element" && newVNode.key != null) {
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
    const reference = liveChildAt(parent, cursor);
    if (reference !== node) {
      parent.insertBefore(node, reference);
    }
    cursor++;
  }
  for (const node of oldNodes) {
    if (!matched.has(node) && node.parentNode === parent) {
      removeNode(node);
    }
  }
}
