/**
 * Delegated salt and bridge attribute parsing for islands.
 *
 * @module
 */

/** Parsed `data-insular-salt-<event>` binding payload. */
export interface SaltBinding {
  /** Transition/action name. */
  readonly action: string;
  /** Optional action argument object. */
  readonly arg?: unknown;
}

/** Parsed `data-insular-bridge-link` command payload. */
export interface BridgeCommand {
  /** CSS selector for the fragment target. */
  readonly target: string;
  /** Swap strategy. */
  readonly swap: string;
  /** History strategy. */
  readonly history: string;
  /** Optional navigation URL. */
  readonly url?: string;
}

/** Handler invoked for delegated salt events. */
export type SaltHandler = (
  binding: SaltBinding,
  event: Event,
  element: Element,
) => void;

/** Parse a salt binding attribute value JSON object. */
export function parseSaltBinding(raw: string | null): SaltBinding | null {
  if (!raw) {
    return null;
  }

  let parsed: unknown;

  try {
    parsed = JSON.parse(raw);
  } catch {
    return null;
  }

  if (
    typeof parsed !== "object" ||
    parsed === null ||
    !Array.isArray((parsed as { a?: unknown }).a)
  ) {
    return null;
  }

  const parts = (parsed as { a: unknown[] }).a;

  if (typeof parts[0] !== "string") {
    return null;
  }

  const binding: SaltBinding = { action: parts[0] };
  return parts.length > 1 ? { ...binding, arg: parts[1] } : binding;
}

/** Parse a bridge link attribute value JSON object. */
export function parseBridgeAttribute(raw: string | null): BridgeCommand | null {
  if (!raw) {
    return null;
  }

  let parsed: unknown;

  try {
    parsed = JSON.parse(raw);
  } catch {
    return null;
  }

  if (typeof parsed !== "object" || parsed === null) {
    return null;
  }

  const record = parsed as Record<string, unknown>;
  const { target, swap, history, url } = record;

  if (
    typeof target !== "string" ||
    typeof swap !== "string" ||
    typeof history !== "string"
  ) {
    return null;
  }

  return typeof url === "string"
    ? { target, swap, history, url }
    : { target, swap, history };
}

/**
 * Delegate salt events on an island root and dispatch parsed bindings.
 *
 * @returns Cleanup function detaching every listener.
 */
export function delegateSalt(
  root: Element,
  events: readonly string[],
  handler: SaltHandler,
): () => void {
  const cleanups: (() => void)[] = [];

  for (const name of events) {
    const attribute = `data-insular-salt-${name}`;
    const listener = (event: Event) => {
      const origin = event.target as Element | null;
      const target = origin?.closest?.(`[${attribute}]`);

      if (!target) {
        return;
      }

      const binding = parseSaltBinding(target.getAttribute(attribute));

      if (binding) {
        handler(binding, event, target);
      }
    };

    root.addEventListener(name, listener);
    cleanups.push(() => root.removeEventListener(name, listener));
  }

  return () => {
    for (const cleanup of cleanups) {
      cleanup();
    }
  };
}
