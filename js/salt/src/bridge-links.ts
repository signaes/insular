/**
 * Salt bridge-links — opt-in Turbo Drive-style link and form interception.
 *
 * @module
 */

import { bridgeRequest } from "./bridge.ts";

/** Attribute emitted by the build step for bridged anchors. */
const LINK_ATTR = "data-insular-bridge-link";

/** Attribute emitted by the build step for bridged forms. */
const FORM_ATTR = "data-insular-bridge-form";

/** Runtime configuration stored in a bridge attribute. */
interface BridgeConfig {
  /** Selector or keyword describing where to place the response. */
  target?: string;

  /** How to insert the response HTML. */
  swap?: string;
}

function parseConfig(raw: string | null): BridgeConfig {
  if (!raw) {
    return {};
  }

  try {
    return JSON.parse(raw) as BridgeConfig;
  } catch {
    return {};
  }
}

function locationHref(): string {
  if (typeof location !== "undefined") {
    return location.href;
  }

  return "http://localhost/";
}

function isSameOrigin(url: string): boolean {
  try {
    return new URL(url, locationHref()).origin === new URL(locationHref()).origin;
  } catch {
    return false;
  }
}

function resolveUrl(href: string | null): string {
  return new URL(href ?? "", locationHref()).href;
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
    ) {
      return;
    }

    const url = resolveUrl(el.getAttribute("href"));

    if (!isSameOrigin(url)) {
      return;
    }

    event.preventDefault();
    const config = parseConfig(el.getAttribute(LINK_ATTR));

    bridgeRequest({
      method: "GET",
      url,
      target: config.target ?? "document",
      swap: config.swap ?? "innerHTML",
      event,
    });
  });
}

function mountForm(el: HTMLFormElement): void {
  el.addEventListener("submit", (event) => {
    if (event.defaultPrevented) {
      return;
    }

    event.preventDefault();
    const config = parseConfig(el.getAttribute(FORM_ATTR));
    const method = (el.getAttribute("method") ?? "GET").toUpperCase();
    const action = resolveUrl(el.getAttribute("action"));
    const formData = new FormData(el);
    let url = action;
    let body: BodyInit | null = null;

    if (method === "GET") {
      const params = new URLSearchParams(formData as unknown as Record<string, string>);
      const urlObj = new URL(url);
      urlObj.search = params.toString();
      url = urlObj.href;
    } else {
      body = formData;
    }

    bridgeRequest({
      method,
      url,
      target: config.target ?? "document",
      swap: config.swap ?? "innerHTML",
      event,
      body,
    });
  });
}

/**
 * Scan `scope` for `[data-insular-bridge-link]` and `[data-insular-bridge-form]`
 * and attach interception listeners.
 */
export function mountBridgeLinks(scope: ParentNode = document): void {
  for (const el of scope.querySelectorAll(`[${LINK_ATTR}]`)) {
    mountLink(el as HTMLAnchorElement);
  }

  for (const el of scope.querySelectorAll(`[${FORM_ATTR}]`)) {
    mountForm(el as HTMLFormElement);
  }
}
