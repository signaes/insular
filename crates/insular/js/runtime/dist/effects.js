/** Focus a matching element, optionally selecting its text. */
export function focusOn(selector, options = {}) {
  return options.select ? {
    t: "focus",
    selector,
    select: true
  } : {
    t: "focus",
    selector
  };
}
/** Scroll a matching element into view. */
export function scrollIntoView(selector, options = {}) {
  return options.block ? {
    t: "scrollIntoView",
    selector,
    block: options.block
  } : {
    t: "scrollIntoView",
    selector
  };
}
/** Schedule a follow-up transition action after `ms` milliseconds. */
export function after(ms, action, arg) {
  return arg === undefined ? {
    t: "after",
    ms,
    action
  } : {
    t: "after",
    ms,
    action,
    arg
  };
}
/** Dispatch a follow-up transition action when the matching animation ends. */
export function animationEnd(selector, action) {
  return {
    t: "animationend",
    selector,
    action
  };
}
/** Request a server fragment through the Insular bridge and swap it in. */
export function request(options) {
  return {
    t: "request",
    ...options
  };
}
/** Submit a form as a bridge request. Alias for {@link request}. */
export const submitForm = request;
/** Push a URL onto the browser history. */
export function historyPush(url) {
  return {
    t: "history",
    url,
    mode: "push"
  };
}
/** Replace the current browser history URL. */
export function historyReplace(url) {
  return {
    t: "history",
    url,
    mode: "replace"
  };
}
/** Write a value to session or local storage. */
export function storageSet(area, key, value) {
  return {
    t: "storage",
    area,
    op: "set",
    key,
    value
  };
}
/** Remove a value from session or local storage. */
export function storageRemove(area, key) {
  return {
    t: "storage",
    area,
    op: "remove",
    key
  };
}
/** Emit a custom DOM event from the island root. */
export function emitEvent(name, detail) {
  return detail === undefined ? {
    t: "emit",
    name
  } : {
    t: "emit",
    name,
    detail
  };
}
/** Publish a value on a cross-island channel for any subscribed island. */
export function broadcast(name, detail) {
  return detail === undefined ? {
    t: "broadcast",
    name
  } : {
    t: "broadcast",
    name,
    detail
  };
}
