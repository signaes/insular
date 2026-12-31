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
/** Push or replace a URL in the window history; missing windows are a no-op. */
export function updateHistoryUrl(doc, url, mode) {
  if (!url || mode === "none") {
    return;
  }
  const view = doc.defaultView;
  if (!view?.history) {
    return;
  }
  if (mode === "replace") {
    view.history.replaceState(null, "", url);
  } else {
    view.history.pushState(null, "", url);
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
  const query = params.toString();
  const isGet = method.toUpperCase() === "GET";
  const baseUrl = command.url ?? "";
  const url = hasBody && isGet ? `${baseUrl}${baseUrl.includes("?") ? "&" : "?"}${query}` : baseUrl;
  const body = hasBody && !isGet ? query : undefined;
  if (body !== undefined) {
    headers["Content-Type"] = "application/x-www-form-urlencoded";
  }
  try {
    const response = await fetchImpl(url, {
      method,
      ...body !== undefined ? { body } : {},
      headers
    });
    if (!response.ok) {
      throw new Error(`HTTP ${response.status}`);
    }
    swapBridgeHtml(target, await response.text(), command.swap);
    const requested = options.history ?? "none";
    const historyMode = requested === "none" ? "none" : requested === "replace" || command.history === "replace" ? "replace" : "push";
    updateHistoryUrl(doc, command.url ?? "", historyMode);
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
