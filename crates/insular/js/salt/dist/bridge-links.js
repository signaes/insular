/** Salt bridge-links: link/form interception. @module */
import { bridgeRequest } from "./bridge.js";
import { fail, isStringArray, parseObject } from "./core.js";
const LINK_ATTR = "data-insular-bridge-link";
const FORM_ATTR = "data-insular-bridge-form";
/** Parse a bridge config attribute. */
export function parseBridgeConfig(raw) {
  if (!raw) return {
    ok: true,
    value: {}
  };
  const parsed = parseObject(raw);
  if (!parsed.ok) return parsed;
  const { target: rawTarget, swap: rawSwap } = parsed.value;
  const errors = [];
  const target = rawTarget === undefined || typeof rawTarget === "string" || isStringArray(rawTarget) ? rawTarget : (errors.push("invalid target"), undefined);
  const swap = rawSwap === undefined || typeof rawSwap === "string" ? rawSwap : (errors.push("invalid swap"), undefined);
  if (errors.length > 0) return fail(errors.join("; "));
  return {
    ok: true,
    value: {
      target,
      swap
    }
  };
}
function readConfig(raw, label) {
  const parsed = parseBridgeConfig(raw);
  if (parsed.ok) return parsed.value;
  console.error(`insular: ${label}: ${parsed.error}`);
  return {};
}
function locationHref() {
  if (typeof location !== "undefined") return location.href;
  return "http://localhost/";
}
function isSameOrigin(url) {
  return new URL(url, locationHref()).origin === new URL(locationHref()).origin;
}
function resolveUrl(href) {
  try {
    return new URL(href ?? "", locationHref()).href;
  } catch {
    return null;
  }
}
function formDataParams(formData) {
  const params = new URLSearchParams();
  formData.forEach((value, key) => params.append(key, typeof value === "string" ? value : value.name));
  return params;
}
function bridgeWithConfig(event, method, url, config, body) {
  bridgeRequest({
    method,
    url,
    target: config.target ?? "document",
    swap: config.swap ?? "innerHTML",
    event,
    body
  });
}
function mountLink(el) {
  el.addEventListener("click", (event) => {
    if (event.defaultPrevented || event.button !== 0 || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
    const url = resolveUrl(el.getAttribute("href"));
    if (!url || !isSameOrigin(url)) return;
    event.preventDefault();
    const config = readConfig(el.getAttribute(LINK_ATTR), "bridge-link");
    bridgeWithConfig(event, "GET", url, config);
  });
}
function mountForm(el) {
  el.addEventListener("submit", (event) => {
    if (event.defaultPrevented) return;
    const action = resolveUrl(el.getAttribute("action"));
    if (!action) return;
    event.preventDefault();
    const config = readConfig(el.getAttribute(FORM_ATTR), "bridge-form");
    const method = (el.getAttribute("method") ?? "GET").toUpperCase();
    const formData = new FormData(el);
    let url = action;
    let body = null;
    if (method === "GET") {
      const params = formDataParams(formData);
      const urlObj = new URL(url);
      urlObj.search = params.toString();
      url = urlObj.href;
    } else {
      body = formData;
    }
    bridgeWithConfig(event, method, url, config, body);
  });
}
/** Intercept bridged links and forms. */
export function mountBridgeLinks(scope = document) {
  for (const el of scope.querySelectorAll(`[${LINK_ATTR}]`)) mountLink(el);
  for (const el of scope.querySelectorAll(`[${FORM_ATTR}]`)) mountForm(el);
}
