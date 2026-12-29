/** Find a CSRF token in a hidden input or meta tag inside root. */
export function findCsrfToken(root) {
  for (const node of Array.from(root.querySelectorAll("*"))) {
    const element = node;
    if (typeof element.tagName !== "string" || typeof element.getAttribute !== "function") {
      continue;
    }
    const tag = element.tagName.toLowerCase();
    const name = element.getAttribute("name");
    if (tag === "input" && name === "csrf_token" || tag === "meta" && name === "csrf-token") {
      const value = element.getAttribute("value") ?? element.getAttribute("content");
      if (value) {
        return value;
      }
    }
  }
  return null;
}
/** Encode form fields plus an optional CSRF token as URL-encoded body. */
export function encodeBridgeForm(data, csrfToken) {
  const params = new URLSearchParams();
  if (data) {
    for (const [key, value] of Object.entries(data)) {
      params.append(key, value);
    }
  }
  if (csrfToken && !params.has("csrf_token")) {
    params.append("csrf_token", csrfToken);
  }
  return params;
}
/** Apply swapped HTML into a target element. */
export function swapBridgeHtml(target, html, swap) {
  const element = target;
  switch (swap) {
    case "outerHTML":
      element.outerHTML = html;
      break;
    case "append":
      element.insertAdjacentHTML?.("beforeend", html);
      break;
    case "prepend":
      element.insertAdjacentHTML?.("afterbegin", html);
      break;
    case "none": break;
    default: element.innerHTML = html;
  }
}
function updateHistory(doc, command, history) {
  if (!command.url || history === "none") {
    return;
  }
  const view = doc.defaultView;
  if (!view?.history) {
    return;
  }
  if (history === "replace" || command.history === "replace") {
    view.history.replaceState(null, "", command.url);
  } else {
    view.history.pushState(null, "", command.url);
  }
}
/**
* Execute a bridge command against a target, swapping returned HTML.
*
* @returns Whether the request succeeded.
*/
export async function submitBridge(command, options = {}) {
  const doc = options.doc ?? document;
  const fetchImpl = options.fetchImpl ?? globalThis.fetch;
  const target = doc.querySelector(command.target);
  if (!target || typeof fetchImpl !== "function") {
    return false;
  }
  const token = options.csrfToken ?? findCsrfToken(doc);
  const params = encodeBridgeForm(options.data, token);
  const hasBody = params.toString().length > 0;
  const method = options.method ?? (hasBody ? "POST" : "GET");
  const headers = { "X-Insular-Bridge": "1" };
  if (hasBody) {
    headers["Content-Type"] = "application/x-www-form-urlencoded";
  }
  try {
    const response = await fetchImpl(command.url ?? "", {
      method,
      ...hasBody ? { body: params.toString() } : {},
      headers
    });
    if (!response.ok) {
      throw new Error(`HTTP ${response.status}`);
    }
    swapBridgeHtml(target, await response.text(), command.swap);
    updateHistory(doc, command, options.history ?? "none");
    target.dispatchEvent(new CustomEvent("insular:render", { bubbles: true }));
    return true;
  } catch (error) {
    target.dispatchEvent(new CustomEvent("insular:bridge-error", {
      bubbles: true,
      detail: {
        url: command.url ?? "",
        error: String(error)
      }
    }));
    return false;
  }
}
