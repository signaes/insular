/**
* Focus trap, keyboard and visibility helpers for island UIs.
*
* @module
*/
const FOCUSABLE_TAGS = new Set([
  "a",
  "button",
  "input",
  "select",
  "textarea",
  "summary",
  "area"
]);
/** Collect focusable descendants of a container. */
export function focusableElements(container) {
  const nodes = container.querySelectorAll("*");
  const result = [];
  for (const node of Array.from(nodes)) {
    const element = node;
    if (typeof element.tagName !== "string" || typeof element.getAttribute !== "function") {
      continue;
    }
    const tag = element.tagName.toLowerCase();
    const tabindex = element.getAttribute("tabindex");
    const disabled = element.hasAttribute?.("disabled") ?? false;
    const href = element.getAttribute("href");
    if (disabled) {
      continue;
    }
    if (FOCUSABLE_TAGS.has(tag) && (tag !== "a" || href != null)) {
      result.push(node);
      continue;
    }
    if (tabindex != null && Number(tabindex) >= 0) {
      result.push(node);
    }
  }
  return result;
}
/** Pick the next focusable element wrapping at both ends. */
export function nextFocusTarget(elements, current, backwards) {
  if (elements.length === 0) {
    return null;
  }
  const index = current ? elements.indexOf(current) : -1;
  if (index < 0) {
    return backwards ? elements[elements.length - 1] : elements[0];
  }
  const next = backwards ? index - 1 : index + 1;
  if (next < 0) {
    return elements[elements.length - 1];
  }
  if (next >= elements.length) {
    return elements[0];
  }
  return elements[next];
}
/**
* Trap Tab focus inside a container and restore focus when destroyed.
*
* @returns Cleanup function.
*/
export function installFocusTrap(container, options = {}) {
  const doc = options.doc ?? document;
  const previous = doc.activeElement;
  const focusables = focusableElements(container);
  const initial = options.initialFocus ?? focusables[0] ?? container;
  initial.focus?.();
  const keydown = (event) => {
    const keyboard = event;
    if (keyboard.key === "Escape") {
      options.onEscape?.();
      return;
    }
    if (keyboard.key !== "Tab") {
      return;
    }
    const items = focusableElements(container);
    if (items.length === 0) {
      keyboard.preventDefault?.();
      return;
    }
    const active = doc.activeElement;
    const next = nextFocusTarget(items, active, keyboard.shiftKey);
    if (next) {
      keyboard.preventDefault?.();
      next.focus();
    }
  };
  container.addEventListener("keydown", keydown);
  return () => {
    container.removeEventListener("keydown", keydown);
    if (options.restoreFocus !== false) {
      previous?.focus?.();
    }
  };
}
/** Whether the target rect is fully inside the container rect. */
export function rectInside(container, target) {
  return target.top >= container.top && target.bottom <= container.bottom && target.left >= container.left && target.right <= container.right;
}
/** Whether the document's window prefers reduced motion. */
export function prefersReducedMotion(doc) {
  return doc.defaultView?.matchMedia?.("(prefers-reduced-motion: reduce)").matches === true;
}
/**
* Scroll a target into view only when it is not fully visible, respecting
* reduced-motion preferences.
*
* @returns Whether a scroll was requested.
*/
export function scrollIntoViewSafe(target, options = {}) {
  const doc = options.doc ?? target.ownerDocument ?? document;
  const container = options.container;
  let visible = false;
  if (container && typeof container.getBoundingClientRect === "function" && typeof target.getBoundingClientRect === "function") {
    visible = rectInside(container.getBoundingClientRect(), target.getBoundingClientRect());
  }
  if (visible) {
    return false;
  }
  const reduces = prefersReducedMotion(doc);
  const behavior = reduces ? "auto" : "smooth";
  target.scrollIntoView?.({
    block: "nearest",
    behavior
  });
  return true;
}
