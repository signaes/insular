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
* Patch an existing DOM node so it matches a new virtual node.
*
* @param node - Existing DOM node.
* @param newVNode - Desired virtual node.
* @param oldVNode - Previous virtual node.
* @param doc - Document to use for creation.
*/
export function patch(node, newVNode, oldVNode, doc = document) {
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
function removeNode(node) {
  if (node.parentNode) {
    node.parentNode.removeChild(node);
  }
}
function replaceNode(oldNode, newNode) {
  if (oldNode.parentNode) {
    oldNode.parentNode.replaceChild(newNode, oldNode);
  }
}
function sameVNode(a, b) {
  if (a === b) {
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
  if (key.startsWith("on") && typeof value === "function") {
    const event = key.slice(2).toLowerCase();
    if (typeof oldValue === "function") {
      el.removeEventListener(event, oldValue);
    }
    el.addEventListener(event, value);
    return;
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
  if (key.startsWith("on") && typeof value === "function") {
    const event = key.slice(2).toLowerCase();
    el.removeEventListener(event, value);
    return;
  }
  el.removeAttribute(key);
}
function patchChildren(parent, newChildren, oldChildren, doc) {
  const oldLen = oldChildren.length;
  const newLen = newChildren.length;
  // Remove surplus children from the end so earlier indices stay stable.
  for (let i = oldLen - 1; i >= newLen; i--) {
    const node = parent.childNodes[i];
    if (node) {
      removeNode(node);
    }
  }
  const common = Math.min(oldLen, newLen);
  for (let i = 0; i < common; i++) {
    const oldChildVNode = oldChildren[i];
    const newChildVNode = newChildren[i];
    const node = parent.childNodes[i];
    if (!newChildVNode && node) {
      removeNode(node);
      continue;
    }
    if (!oldChildVNode && newChildVNode) {
      const newNode = create(newChildVNode, doc);
      if (newNode) {
        parent.appendChild(newNode);
      }
      continue;
    }
    if (oldChildVNode && newChildVNode && node) {
      patch(node, newChildVNode, oldChildVNode, doc);
    }
  }
  for (let i = oldLen; i < newLen; i++) {
    const newNode = create(newChildren[i], doc);
    if (newNode) {
      parent.appendChild(newNode);
    }
  }
}
