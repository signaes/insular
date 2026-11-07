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

import { withViewTransition } from "./view-transitions.ts";

/** Attribute emitted by the build step for SSE stream bindings. */
const ATTR = "data-insular-bridge-stream";

/** Payload delivered by an SSE message. */
interface StreamMessage {
  /** Selector or keyword describing where to place the response. */
  target?: string;

  /** Response HTML. */
  html?: string;

  /** How to insert the response HTML. Defaults to `innerHTML`. */
  swap?: string;
}

/** Elements that already have an active stream mounted. */
const mounted = new WeakSet<Element>();

function parseMessage(data: string): StreamMessage | null {
  try {
    return JSON.parse(data) as StreamMessage;
  } catch {
    return null;
  }
}

function resolveTargets(owner: Element, target?: string): Element[] {
  if (!target || target === "self") {
    return [owner];
  }

  if (target === "document") {
    return [document.body];
  }

  return Array.from(document.querySelectorAll(target));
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

function handleMessage(owner: Element, data: string): void {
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

function openStream(el: Element, url: string): void {
  if (typeof EventSource === "undefined") {
    return;
  }

  const source = new EventSource(url);
  source.addEventListener("message", (event) => {
    handleMessage(el, (event as MessageEvent).data);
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
export function mountBridgeStreams(scope: ParentNode = document): void {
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
