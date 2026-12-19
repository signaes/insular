/** Salt bridge-stream: SSE fragment updates. @module */

import { swapTargets } from "./bridge.ts";
import { type ParseResult, parseFields } from "./core.ts";

const ATTR = "data-insular-bridge-stream";

interface StreamMessage {
  target?: string;

  html?: string;

  swap?: string;
}

const mounted = new WeakSet<Element>();

/** Parse an SSE message. */
export function parseStreamMessage(data: string): ParseResult<StreamMessage> {
  const parsed = parseFields(data, { target: false, html: false, swap: false });
  if (!parsed.ok) return parsed;
  const { target, html, swap } = parsed.value.fields;
  return { ok: true, value: { target, html, swap } };
}

function resolveTargets(owner: Element, target?: string): Element[] {
  if (!target || target === "self") return [owner];

  if (target === "document") return [document.body];

  try {
    return Array.from(document.querySelectorAll(target));
  } catch (error) {
    console.error(
      `insular: stream: invalid target selector "${target}": ${String(error)}`,
    );
    return [];
  }
}

function handleMessage(owner: Element, data: string): void {
  const parsed = parseStreamMessage(data);

  if (!parsed.ok) {
    console.error(`insular: stream: ${parsed.error}`);
    return;
  }

  const message = parsed.value;
  const html = message.html ?? "";
  const swap = message.swap ?? "innerHTML";
  const targets = resolveTargets(owner, message.target);

  swapTargets(targets, html, swap);
}

function openStream(el: Element, url: string): void {
  if (typeof EventSource === "undefined") return;

  const source = new EventSource(url);
  source.addEventListener("message", (event) => {
    handleMessage(el, (event as MessageEvent).data);
  });
  // Browsers reconnect SSE automatically; keep the stream open on errors.
  source.addEventListener("error", () => {});
}

/** Open SSE streams in scope. */
export function mountBridgeStreams(scope: ParentNode = document): void {
  for (const el of scope.querySelectorAll(`[${ATTR}]`)) {
    if (mounted.has(el)) continue;

    const url = el.getAttribute(ATTR);
    if (!url) continue;

    mounted.add(el);
    openStream(el, url);
  }
}
