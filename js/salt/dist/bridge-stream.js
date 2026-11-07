/**
* Salt bridge-stream — Server-Sent Event fragment updates.
*
* Elements with `data-insular-bridge-stream="<url>"` open an `EventSource` to
* that URL. Each SSE `message` event is expected to carry a JSON payload of the
* form `{ target?, html?, swap? }`. The `html` is swapped into the resolved
* target(s) and `insular:render` is dispatched so salt and islands re-bind.
*
* @module
*/
import { withViewTransition } from "./view-transitions.js";
/** Attribute emitted by the build step for SSE stream bindings. */
const ATTR = "data-insular-bridge-stream";
/** Elements that already have an active stream mounted. */
const mounted = new WeakSet();
function parseMessage(data) {
  try {
    return JSON.parse(data);
  } catch {
    return null;
  }
}
function resolveTargets(owner, target) {
  if (!target || target === "self") {
    return [owner];
  }
  if (target === "document") {
    return [document.body];
  }
  return Array.from(document.querySelectorAll(target));
}
function applySwap(target, html, swap) {
  switch (swap) {
    case "outerHTML":
      target.outerHTML = html;
      break;
    case "append":
      target.insertAdjacentHTML("beforeend", html);
      break;
    case "prepend":
      target.insertAdjacentHTML("afterbegin", html);
      break;
    case "none": break;
    case "innerHTML":
    default: target.innerHTML = html;
  }
}
function handleMessage(owner, data) {
  const message = parseMessage(data);
  if (!message) {
    return;
  }
  const html = message.html ?? "";
  const swap = message.swap ?? "innerHTML";
  const targets = resolveTargets(owner, message.target);
  withViewTransition(() => {
    for (const target of targets) {
      applySwap(target, html, swap);
      target.dispatchEvent(new CustomEvent("insular:render", { bubbles: true }));
    }
  });
}
function openStream(el, url) {
  if (typeof EventSource === "undefined") {
    return;
  }
  const source = new EventSource(url);
  source.addEventListener("message", (event) => {
    handleMessage(el, event.data);
  });
  source.addEventListener("error", () => {
    // Browsers reconnect automatically for some error types. We intentionally
    // do not close the connection here so standard SSE semantics are preserved.
  });
}
/**
* Scan `scope` for `[data-insular-bridge-stream]` and open an SSE connection
* for each element that does not already have one.
*/
export function mountBridgeStreams(scope = document) {
  for (const el of scope.querySelectorAll(`[${ATTR}]`)) {
    if (mounted.has(el)) {
      continue;
    }
    const url = el.getAttribute(ATTR);
    if (!url) {
      continue;
    }
    mounted.add(el);
    openStream(el, url);
  }
}
