/** Salt bridge: HTMX-style requests. @module */

import {
  type ParseResult,
  fail,
  readNonEmptyStringArg,
  readOptionalStringArg,
  readOptionalTargetArg,
} from "./core.ts";
import { resolveTargets } from "./targets.ts";
import { withViewTransition } from "./view-transitions.ts";

const REQUESTING_ATTR = "data-insular-bridge-requesting";

/** Options for bridgeRequest. */
export interface BridgeOptions {
  method: string;

  url: string;

  /** Selector(s), keyword (self/document), or scope target. */
  target?: unknown;

  /** Swap mode (default innerHTML). */
  swap?: string;

  body?: BodyInit | null;

  headers?: Record<string, string>;

  event: Event;
}

/** Parsed bridge action arguments. */
export interface BridgeActionArgs {
  url: string;

  target: unknown;

  swap: string | undefined;
}

/** Validate bridge action arguments before starting a request. */
export function parseBridgeActionArgs(
  args: unknown[],
): ParseResult<BridgeActionArgs> {
  const errors: string[] = [];
  const url = readNonEmptyStringArg(args, 0, "url", errors);
  const target = readOptionalTargetArg(args, 1, "target", errors);
  const swap = readOptionalStringArg(args, 2, "swap", errors);

  if (errors.length > 0 || url === undefined) return fail(errors.join("; "));

  return { ok: true, value: { url, target, swap } };
}

/** Fetch and swap response HTML into targets. Returns whether the request succeeded. */
export async function bridgeRequest(options: BridgeOptions): Promise<boolean> {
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

  for (const el of targets) el.setAttribute(REQUESTING_ATTR, "");

  try {
    const response = await fetch(url, {
      method,
      body,
      headers: { "X-Insular-Bridge": "1", ...headers },
    });

    if (!response.ok) throw new Error(`HTTP ${response.status}`);

    const html = await response.text();

    swapTargets(targets, html, swap);
    return true;
  } catch (error) {
    for (const el of targets) {
      el.dispatchEvent(
        new CustomEvent("insular:bridge-error", {
          detail: { url, error: String(error) },
          bubbles: true,
        }),
      );
    }
    return false;
  } finally {
    for (const el of targets) el.removeAttribute(REQUESTING_ATTR);
  }
}

export function swapTargets(
  targets: Element[],
  html: string,
  swap: string,
): void {
  withViewTransition(() => {
    for (const el of targets) {
      applySwap(el, html, swap);
      el.dispatchEvent(new CustomEvent("insular:render", { bubbles: true }));
    }
  });
}

export function formBody(event: Event): FormData | undefined {
  const trigger = event.currentTarget;
  return trigger instanceof HTMLFormElement ? new FormData(trigger) : undefined;
}

export function applySwap(target: Element, html: string, swap: string): void {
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
