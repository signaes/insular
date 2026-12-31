/**
 * Bridge command execution for TSX islands: CSRF-safe form encoding, request
 * dispatch and HTML swapping.
 *
 * @module
 */

import type { BridgeCommand } from "./events.ts";

/** One encoded form field entry, preserving repeated names. */
export type BridgeField = readonly [name: string, value: string];

/** Options for {@link submitBridge}. */
export interface BridgeSubmitOptions {
  readonly doc?: Document;
  readonly fetchImpl?: typeof fetch;
  readonly data?: Readonly<Record<string, string>>;
  readonly fields?: readonly BridgeField[];
  readonly csrfToken?: string;
  readonly method?: string;
  readonly history?: "push" | "replace" | "none";
}

/** Find a CSRF token in a hidden input or meta tag inside root. */
export function findCsrfToken(root: ParentNode): string | null {
  for (const node of Array.from(root.querySelectorAll("*"))) {
    const element = node as unknown as {
      tagName?: unknown;
      getAttribute?: (name: string) => string | null;
    };

    if (
      typeof element.tagName !== "string" ||
      typeof element.getAttribute !== "function"
    ) {
      continue;
    }

    const tag = element.tagName.toLowerCase();
    const name = element.getAttribute("name");

    if (
      (tag === "input" && name === "csrf_token") ||
      (tag === "meta" && name === "csrf-token")
    ) {
      const value =
        element.getAttribute("value") ?? element.getAttribute("content");

      if (value) {
        return value;
      }
    }
  }

  return null;
}

/** Encode form fields plus an optional CSRF token as URL-encoded body. */
export function encodeBridgeForm(
  data: Readonly<Record<string, string>> | undefined,
  csrfToken?: string | null,
  fields?: readonly BridgeField[],
): URLSearchParams {
  const params = new URLSearchParams();

  if (data) {
    for (const [key, value] of Object.entries(data)) {
      params.append(key, value);
    }
  }

  if (fields) {
    for (const [key, value] of fields) {
      params.append(key, value);
    }
  }

  if (csrfToken && !params.has("csrf_token")) {
    params.append("csrf_token", csrfToken);
  }

  return params;
}

/** Apply swapped HTML into a target element. */
export function swapBridgeHtml(
  target: Element,
  html: string,
  swap: string,
): void {
  const element = target as unknown as {
    innerHTML: string;
    outerHTML: string;
    insertAdjacentHTML?: (position: string, markup: string) => void;
  };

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
    case "none":
      break;
    default:
      element.innerHTML = html;
  }
}

/** History update mode for {@link updateHistoryUrl}. */
export type HistoryMode = "push" | "replace" | "none";

/** Push or replace a URL in the window history; missing windows are a no-op. */
export function updateHistoryUrl(
  doc: Document,
  url: string,
  mode: HistoryMode,
): void {
  if (!url || mode === "none") {
    return;
  }

  const view = doc.defaultView;

  if (!view?.history) {
    return;
  }

  try {
    if (mode === "replace") {
      view.history.replaceState(null, "", url);
    } else {
      view.history.pushState(null, "", url);
    }
  } catch (error) {
    console.error("insular history failed:", error);
  }
}

/**
 * Execute a bridge command against a target, swapping returned HTML.
 *
 * @returns Whether the request succeeded.
 */
export async function submitBridge(
  command: BridgeCommand,
  options: BridgeSubmitOptions = {},
): Promise<boolean> {
  const doc = options.doc ?? document;
  const fetchImpl = options.fetchImpl ?? globalThis.fetch;
  const target = doc.querySelector(command.target);

  if (!target || typeof fetchImpl !== "function") {
    return false;
  }

  const token = options.csrfToken ?? findCsrfToken(doc);
  const params = encodeBridgeForm(options.data, token, options.fields);
  const query = params.toString();
  const hasBody = query.length > 0;
  const method = options.method ?? (hasBody ? "POST" : "GET");
  const headers: Record<string, string> = { "X-Insular-Bridge": "1" };
  const isGet = method.toUpperCase() === "GET";
  const baseUrl = command.url ?? "";
  const url =
    hasBody && isGet
      ? `${baseUrl}${baseUrl.includes("?") ? "&" : "?"}${query}`
      : baseUrl;
  const body = hasBody && !isGet ? query : undefined;

  if (body !== undefined) {
    headers["Content-Type"] = "application/x-www-form-urlencoded";
  }

  try {
    const response = await fetchImpl(url, {
      method,
      ...(body !== undefined ? { body } : {}),
      headers,
    });

    if (!response.ok) {
      throw new Error(`HTTP ${response.status}`);
    }

    swapBridgeHtml(target, await response.text(), command.swap);
    const requested = options.history ?? "none";
    const historyMode: HistoryMode =
      requested === "none"
        ? "none"
        : requested === "replace" || command.history === "replace"
          ? "replace"
          : "push";
    updateHistoryUrl(doc, command.url ?? "", historyMode);
    target.dispatchEvent(new CustomEvent("insular:render", { bubbles: true }));

    return true;
  } catch (error) {
    target.dispatchEvent(
      new CustomEvent("insular:bridge-error", {
        bubbles: true,
        detail: { url: command.url ?? "", error: String(error) },
      }),
    );

    return false;
  }
}
