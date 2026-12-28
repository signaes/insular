/**
 * Salt action: reflect state in the browser URL without navigating.
 *
 * @module
 */

import { resolveTargets } from "../targets.ts";

type Mode = "replace" | "push";

function isMode(value: unknown): value is Mode {
  return value === "replace" || value === "push";
}

function currentHistory(): History | undefined {
  if (typeof history === "undefined") return undefined;
  return history;
}

function urlFromTargets(
  target: unknown,
  attr: string,
  event: Event,
): string | undefined {
  for (const el of resolveTargets(target, event)) {
    const value = el.getAttribute(attr);
    if (typeof value === "string" && value.length > 0) return value;
  }
  return undefined;
}

function resolveUrl(
  event: Event,
  args: unknown[],
): { url: string; mode: Mode } | undefined {
  if (args.length >= 3) {
    const [target, attr, rawMode] = args;

    if (typeof attr !== "string" || attr.length === 0) {
      console.error(
        `insular: set-url requires a non-empty attribute name: ${String(attr)}`,
      );
      return undefined;
    }

    if (!isMode(rawMode)) {
      console.error(
        `insular: set-url mode must be "replace" or "push": ${String(rawMode)}`,
      );
      return undefined;
    }

    const url = urlFromTargets(target, attr, event);
    if (url === undefined) return undefined;

    return { url, mode: rawMode };
  }

  const [rawUrl, rawMode] = args;

  if (!isMode(rawMode)) {
    console.error(
      `insular: set-url mode must be "replace" or "push": ${String(rawMode)}`,
    );
    return undefined;
  }

  if (typeof rawUrl !== "string") {
    console.error(`insular: set-url requires a string URL: ${String(rawUrl)}`);
    return undefined;
  }

  if (rawUrl.length === 0) return undefined;

  return { url: rawUrl, mode: rawMode };
}

/**
 * Update the browser URL without navigating.
 *
 * Arguments: `[url, mode]` writes a static literal `url`; `[target, attr, mode]`
 * reads `attr` from the first resolved target with a non-empty value. `mode` is
 * `"replace"` (`history.replaceState`) or `"push"` (`history.pushState`).
 */
export function setUrl(event: Event, args: unknown[]): void {
  const resolved = resolveUrl(event, args);
  if (resolved === undefined) return;

  const historyApi = currentHistory();
  if (historyApi === undefined) return;

  if (resolved.mode === "push")
    historyApi.pushState(historyApi.state, "", resolved.url);
  else historyApi.replaceState(historyApi.state, "", resolved.url);
}
