/**
 * Salt bridge — HTMX-style HTTP requests triggered by salt events.
 *
 * @module
 */

import { resolveTargets } from "./targets.ts";
import { withViewTransition } from "./view-transitions.ts";

/** Attribute added to a target while its bridge request is in flight. */
const REQUESTING_ATTR = "data-insular-bridge-requesting";

/** Options passed to {@link bridgeRequest}. */
export interface BridgeOptions {
  /** HTTP method. */
  method: string;

  /** Request URL. */
  url: string;

  /**
   * Where to place the response.
   *
   * - `self` or omitted → the element that owns the binding.
   * - `document` → `document.body`.
   * - string or array → selectors resolved against the document.
   * - scope target → resolved relative to the trigger.
   */
  target?: unknown;

  /**
   * How to insert the response HTML.
   *
   * Defaults to `innerHTML`.
   */
  swap?: string;

  /** Request body. */
  body?: BodyInit | null;

  /** Additional request headers. */
  headers?: Record<string, string>;

  /** DOM event that triggered the request. */
  event: Event;
}

/**
 * Fetch a URL and swap the response HTML into one or more targets.
 *
 * Dispatches `insular:render` on each target after swapping so salt and islands
 * can re-bind newly introduced markup. On failure dispatches
 * `insular:bridge-error` on each target.
 */
export async function bridgeRequest(options: BridgeOptions): Promise<void> {
  const {
    method,
    url,
    target,
    swap = "innerHTML",
    body,
    headers,
    event,
  } = options;

  const targets = resolveTargets(target, event);

  for (const el of targets) {
    el.setAttribute(REQUESTING_ATTR, "");
  }

  try {
    const response = await fetch(url, {
      method,
      body,
      headers: { "X-Insular-Bridge": "1", ...headers },
    });

    if (!response.ok) {
      throw new Error(`HTTP ${response.status}`);
    }

    const html = await response.text();

    withViewTransition(() => {
      for (const el of targets) {
        applySwap(el, html, swap);
        el.dispatchEvent(new CustomEvent("insular:render", { bubbles: true }));
      }
    });
  } catch (error) {
    for (const el of targets) {
      el.dispatchEvent(
        new CustomEvent("insular:bridge-error", {
          detail: { url, error: String(error) },
          bubbles: true,
        }),
      );
    }
  } finally {
    for (const el of targets) {
      el.removeAttribute(REQUESTING_ATTR);
    }
  }
}

function applySwap(target: Element, html: string, swap: string): void {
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
    case "none":
      break;
    case "innerHTML":
    default:
      target.innerHTML = html;
  }
}
