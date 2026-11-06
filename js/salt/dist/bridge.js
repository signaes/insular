/**
* Salt bridge — HTMX-style HTTP requests triggered by salt events.
*
* @module
*/
import { queryTargets } from "./targets.js";
/** Attribute added to a target while its bridge request is in flight. */
const REQUESTING_ATTR = "data-insular-bridge-requesting";
/**
* Resolve a bridge target specification to a list of elements.
*/
export function resolveTarget(target, event) {
  if (target === undefined || target === "self") {
    const el = event.currentTarget;
    return el instanceof Element ? [el] : [];
  }
  if (target === "document") {
    return [document.body];
  }
  if (typeof target === "string" || Array.isArray(target)) {
    return queryTargets(target);
  }
  return [];
}
/**
* Fetch a URL and swap the response HTML into one or more targets.
*
* Dispatches `insular:render` on each target after swapping so salt and islands
* can re-bind newly introduced markup. On failure dispatches
* `insular:bridge-error` on each target.
*/
export async function bridgeRequest(options) {
  const { method, url, target, swap = "innerHTML", body, headers, event } = options;
  const targets = resolveTarget(target, event);
  for (const el of targets) {
    el.setAttribute(REQUESTING_ATTR, "");
  }
  try {
    const response = await fetch(url, {
      method,
      body,
      headers
    });
    if (!response.ok) {
      throw new Error(`HTTP ${response.status}`);
    }
    const html = await response.text();
    for (const el of targets) {
      applySwap(el, html, swap);
      el.dispatchEvent(new CustomEvent("insular:render", { bubbles: true }));
    }
  } catch (error) {
    for (const el of targets) {
      el.dispatchEvent(new CustomEvent("insular:bridge-error", {
        detail: {
          url,
          error: String(error)
        },
        bubbles: true
      }));
    }
  } finally {
    for (const el of targets) {
      el.removeAttribute(REQUESTING_ATTR);
    }
  }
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
