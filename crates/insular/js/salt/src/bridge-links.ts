/** Salt bridge-links: link/form interception. @module */

import { bridgeRequest } from "./bridge.ts";
import {
  type ParseResult,
  fail,
  isObject,
  isStringArray,
  parseObject,
} from "./core.ts";

const LINK_ATTR = "data-insular-bridge-link";

const FORM_ATTR = "data-insular-bridge-form";

const STATE_KEY = "insularBridge";

type BridgeHistoryMode = "push" | "replace" | "none";

interface BridgeConfig {
  target?: string | string[];

  swap?: string;

  history?: BridgeHistoryMode;
}

interface BridgeHistoryRecord {
  target: unknown;

  swap: string;
}

/** Parse a bridge config attribute. */
export function parseBridgeConfig(
  raw: string | null,
): ParseResult<BridgeConfig> {
  if (!raw) return { ok: true, value: {} };
  const parsed = parseObject(raw);
  if (!parsed.ok) return parsed;
  const {
    target: rawTarget,
    swap: rawSwap,
    history: rawHistory,
  } = parsed.value;
  const errors: string[] = [];
  const target =
    rawTarget === undefined ||
    typeof rawTarget === "string" ||
    isStringArray(rawTarget)
      ? rawTarget
      : (errors.push("invalid target"), undefined);
  const swap =
    rawSwap === undefined || typeof rawSwap === "string"
      ? rawSwap
      : (errors.push("invalid swap"), undefined);
  const history =
    rawHistory === undefined || isHistoryMode(rawHistory)
      ? rawHistory
      : (errors.push("invalid history"), undefined);
  if (errors.length > 0) return fail(errors.join("; "));
  return { ok: true, value: { target, swap, history } };
}

function isHistoryMode(value: unknown): value is BridgeHistoryMode {
  return value === "push" || value === "replace" || value === "none";
}

function readConfig(raw: string | null, label: string): BridgeConfig {
  const parsed = parseBridgeConfig(raw);
  if (parsed.ok) return parsed.value;
  console.error(`insular: ${label}: ${parsed.error}`);
  return {};
}

function locationHref(): string {
  if (typeof location !== "undefined") return location.href;

  return "http://localhost/";
}

function isSameOrigin(url: string): boolean {
  return new URL(url, locationHref()).origin === new URL(locationHref()).origin;
}

function resolveUrl(href: string | null): string | null {
  try {
    return new URL(href ?? "", locationHref()).href;
  } catch {
    return null;
  }
}

function formDataParams(formData: FormData): URLSearchParams {
  const params = new URLSearchParams();

  formData.forEach((value, key) =>
    params.append(key, typeof value === "string" ? value : value.name),
  );

  return params;
}

function currentHistory(): History | undefined {
  if (typeof history === "undefined") return undefined;
  return history;
}

function withRecord(state: unknown, record: BridgeHistoryRecord): unknown {
  const base = isObject(state) ? state : {};
  return { ...base, [STATE_KEY]: record };
}

function readRecord(state: unknown): BridgeHistoryRecord | undefined {
  if (!isObject(state)) return undefined;
  const nested = state[STATE_KEY];
  const raw = isObject(nested) ? nested : state;
  const rawTarget = raw.target;
  const rawSwap = raw.swap;
  const hasTarget = typeof rawTarget === "string" || isStringArray(rawTarget);
  const hasSwap = typeof rawSwap === "string";
  if (!hasTarget && !hasSwap) return undefined;
  return {
    target:
      typeof rawTarget === "string" || isStringArray(rawTarget)
        ? rawTarget
        : "document",
    swap: typeof rawSwap === "string" ? rawSwap : "innerHTML",
  };
}

function updateHistory(
  mode: BridgeHistoryMode,
  url: string,
  target: unknown,
  swap: string,
): void {
  if (mode === "none") return;
  const historyApi = currentHistory();
  if (historyApi === undefined) return;
  const record: BridgeHistoryRecord = { target, swap };
  if (mode === "push") {
    historyApi.pushState(withRecord(historyApi.state, record), "", url);
    return;
  }
  historyApi.replaceState(withRecord(historyApi.state, record), "", url);
}

function handlePopState(event: Event): void {
  const historyApi = currentHistory();
  const record = readRecord(historyApi?.state);
  const target = record?.target ?? "document";
  const swap = record?.swap ?? "innerHTML";
  void bridgeRequest({
    method: "GET",
    url: locationHref(),
    target,
    swap,
    event,
  });
}

type PopStateTarget = {
  addEventListener(type: string, listener: (event: Event) => void): void;
};

const popStateInstalled = new WeakSet<object>();

function popStateTarget(): PopStateTarget | undefined {
  if (typeof window !== "undefined") {
    return window as unknown as PopStateTarget;
  }
  const candidate = globalThis as unknown as Partial<PopStateTarget>;
  if (typeof candidate.addEventListener === "function") {
    return candidate as PopStateTarget;
  }
  return undefined;
}

function installPopState(): void {
  const target = popStateTarget();
  if (target === undefined || popStateInstalled.has(target)) return;
  popStateInstalled.add(target);
  target.addEventListener("popstate", handlePopState);
}

function bridgeWithConfig(
  event: Event,
  method: string,
  url: string,
  config: BridgeConfig,
  defaultHistory: BridgeHistoryMode,
  body?: BodyInit | null,
): void {
  const target = config.target ?? "document";
  const swap = config.swap ?? "innerHTML";
  const historyMode = config.history ?? defaultHistory;
  void bridgeRequest({ method, url, target, swap, event, body }).then((ok) => {
    if (ok) updateHistory(historyMode, url, target, swap);
  });
}

function mountLink(el: HTMLAnchorElement): void {
  el.addEventListener("click", (event) => {
    if (
      event.defaultPrevented ||
      (event as MouseEvent).button !== 0 ||
      event.metaKey ||
      event.ctrlKey ||
      event.shiftKey ||
      event.altKey
    )
      return;

    const url = resolveUrl(el.getAttribute("href"));

    if (!url || !isSameOrigin(url)) return;

    event.preventDefault();
    const config = readConfig(el.getAttribute(LINK_ATTR), "bridge-link");

    bridgeWithConfig(event, "GET", url, config, "push");
  });
}

function mountForm(el: HTMLFormElement): void {
  el.addEventListener("submit", (event) => {
    if (event.defaultPrevented) return;

    const action = resolveUrl(el.getAttribute("action"));

    if (!action) return;

    event.preventDefault();
    const config = readConfig(el.getAttribute(FORM_ATTR), "bridge-form");
    const method = (el.getAttribute("method") ?? "GET").toUpperCase();
    const formData = new FormData(el);
    let url = action;
    let body: BodyInit | null = null;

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
export function mountBridgeLinks(scope: ParentNode = document): void {
  installPopState();

  for (const el of scope.querySelectorAll(`[${LINK_ATTR}]`))
    mountLink(el as HTMLAnchorElement);

  for (const el of scope.querySelectorAll(`[${FORM_ATTR}]`))
    mountForm(el as HTMLFormElement);
}
