/** Salt bridge-links: link/form interception. @module */
import { bridgeRequest } from "./bridge.js";
import { fail, isObject, isStringArray, parseObject } from "./core.js";
const LINK_ATTR = "data-insular-bridge-link";
const FORM_ATTR = "data-insular-bridge-form";
const STATE_KEY = "insularBridge";
/** Parse a bridge config attribute. */
export function parseBridgeConfig(raw) {
  if (!raw) return {
    ok: true,
    value: {}
  };
  const parsed = parseObject(raw);
  if (!parsed.ok) return parsed;
  const { target: rawTarget, swap: rawSwap, history: rawHistory } = parsed.value;
  const errors = [];
  const target = rawTarget === undefined || typeof rawTarget === "string" || isStringArray(rawTarget) ? rawTarget : (errors.push("invalid target"), undefined);
  const swap = rawSwap === undefined || typeof rawSwap === "string" ? rawSwap : (errors.push("invalid swap"), undefined);
  const history = rawHistory === undefined || isHistoryMode(rawHistory) ? rawHistory : (errors.push("invalid history"), undefined);
  if (errors.length > 0) return fail(errors.join("; "));
  return {
    ok: true,
    value: {
      target,
      swap,
      history
    }
  };
}
function isHistoryMode(value) {
  return value === "push" || value === "replace" || value === "none";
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
function currentHistory() {
  if (typeof history === "undefined") return undefined;
  return history;
}
function withRecord(state, record) {
  const base = isObject(state) ? state : {};
  return {
    ...base,
    [STATE_KEY]: record
  };
}
function readRecord(state) {
  if (!isObject(state)) return undefined;
  const nested = state[STATE_KEY];
  const raw = isObject(nested) ? nested : state;
  const rawTarget = raw.target;
  const rawSwap = raw.swap;
  const hasTarget = typeof rawTarget === "string" || isStringArray(rawTarget);
  const hasSwap = typeof rawSwap === "string";
  if (!hasTarget && !hasSwap) return undefined;
  return {
    target: typeof rawTarget === "string" || isStringArray(rawTarget) ? rawTarget : "document",
    swap: typeof rawSwap === "string" ? rawSwap : "innerHTML"
  };
}
function updateHistory(mode, url, target, swap) {
  if (mode === "none") return;
  const historyApi = currentHistory();
  if (historyApi === undefined) return;
  const record = {
    target,
    swap
  };
  if (mode === "push") {
    historyApi.pushState(withRecord(historyApi.state, record), "", url);
    return;
  }
  historyApi.replaceState(withRecord(historyApi.state, record), "", url);
}
function handlePopState(event) {
  const historyApi = currentHistory();
  const record = readRecord(historyApi?.state);
  const target = record?.target ?? "document";
  const swap = record?.swap ?? "innerHTML";
  void bridgeRequest({
    method: "GET",
    url: locationHref(),
    target,
    swap,
    event
  });
}
const popStateInstalled = new WeakSet();
function popStateTarget() {
  if (typeof window !== "undefined") {
    return window;
  }
  const candidate = globalThis;
  if (typeof candidate.addEventListener === "function") {
    return candidate;
  }
  return undefined;
}
function installPopState() {
  const target = popStateTarget();
  if (target === undefined || popStateInstalled.has(target)) return;
  popStateInstalled.add(target);
  target.addEventListener("popstate", handlePopState);
}
function bridgeWithConfig(event, method, url, config, defaultHistory, body) {
  const target = config.target ?? "document";
  const swap = config.swap ?? "innerHTML";
  const historyMode = config.history ?? defaultHistory;
  void bridgeRequest({
    method,
    url,
    target,
    swap,
    event,
    body
  }).then((ok) => {
    if (ok) updateHistory(historyMode, url, target, swap);
  });
}
function mountLink(el) {
  el.addEventListener("click", (event) => {
    if (event.defaultPrevented || event.button !== 0 || event.metaKey || event.ctrlKey || event.shiftKey || event.altKey) return;
    const url = resolveUrl(el.getAttribute("href"));
    if (!url || !isSameOrigin(url)) return;
    event.preventDefault();
    const config = readConfig(el.getAttribute(LINK_ATTR), "bridge-link");
    bridgeWithConfig(event, "GET", url, config, "push");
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
    bridgeWithConfig(event, method, url, config, "none", body);
  });
}
/** Intercept bridged links and forms. */
export function mountBridgeLinks(scope = document) {
  installPopState();
  for (const el of scope.querySelectorAll(`[${LINK_ATTR}]`)) mountLink(el);
  for (const el of scope.querySelectorAll(`[${FORM_ATTR}]`)) mountForm(el);
}
