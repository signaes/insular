/**
 * Declarative transition effects: typed values a TSX transition returns
 * alongside its next state (or bridge command). The runtime executes them
 * after render; see `island.ts` for the executor.
 *
 * @module
 */

/** Focus an element inside the island root, optionally selecting its text. */
export interface FocusEffect {
  readonly t: "focus";
  readonly selector: string;
  readonly select?: boolean;
}

/** Scroll an element inside the island root into view. */
export interface ScrollIntoViewEffect {
  readonly t: "scrollIntoView";
  readonly selector: string;
  readonly block?: "center";
}

/** Dispatch a follow-up transition action after a delay. */
export interface AfterEffect {
  readonly t: "after";
  readonly ms: number;
  readonly action: string;
  readonly arg?: unknown;
}

/** Dispatch a follow-up transition action when an animation ends. */
export interface AnimationEndEffect {
  readonly t: "animationend";
  readonly selector: string;
  readonly action: string;
}

/** Submit a bridge request, swap the response and report back by action. */
export interface RequestEffect {
  readonly t: "request";
  readonly url: string;
  readonly method?: "GET" | "POST";
  readonly form?: string;
  readonly target: string;
  readonly swap?: string;
  readonly history?: "push" | "replace" | "none";
  readonly onError?: string;
  readonly onDone?: string;
}

/** Push or replace the browser history URL. */
export interface HistoryEffect {
  readonly t: "history";
  readonly url: string;
  readonly mode: "push" | "replace";
}

/** Set or remove a value in session or local storage. */
export interface StorageEffect {
  readonly t: "storage";
  readonly area: "session" | "local";
  readonly op: "set" | "remove";
  readonly key: string;
  readonly value?: string;
}

/** Broadcast a value to subscribers of a named cross-island channel. */
export interface BroadcastEffect {
  readonly t: "broadcast";
  readonly name: string;
  readonly detail?: unknown;
}

/** Emit a custom DOM event from the island root. */
export interface EmitEffect {
  readonly t: "emit";
  readonly name: string;
  readonly detail?: unknown;
}

/** A declarative effect returned by a TSX transition. */
export type Effect =
  | FocusEffect
  | ScrollIntoViewEffect
  | AfterEffect
  | AnimationEndEffect
  | RequestEffect
  | HistoryEffect
  | StorageEffect
  | EmitEffect
  | BroadcastEffect;

/** Options for {@link request} and {@link submitForm}. */
export type RequestEffectOptions = Omit<RequestEffect, "t">;

/** Focus a matching element, optionally selecting its text. */
export function focusOn(
  selector: string,
  options: { readonly select?: boolean } = {},
): FocusEffect {
  return options.select
    ? { t: "focus", selector, select: true }
    : { t: "focus", selector };
}

/** Scroll a matching element into view. */
export function scrollIntoView(
  selector: string,
  options: { readonly block?: "center" } = {},
): ScrollIntoViewEffect {
  return options.block
    ? { t: "scrollIntoView", selector, block: options.block }
    : { t: "scrollIntoView", selector };
}

/** Schedule a follow-up transition action after `ms` milliseconds. */
export function after(ms: number, action: string, arg?: unknown): AfterEffect {
  return arg === undefined
    ? { t: "after", ms, action }
    : { t: "after", ms, action, arg };
}

/** Dispatch a follow-up transition action when the matching animation ends. */
export function animationEnd(
  selector: string,
  action: string,
): AnimationEndEffect {
  return { t: "animationend", selector, action };
}

/** Request a server fragment through the Insular bridge and swap it in. */
export function request(options: RequestEffectOptions): RequestEffect {
  return { t: "request", ...options };
}

/** Submit a form as a bridge request. Alias for {@link request}. */
export const submitForm = request;

/** Push a URL onto the browser history. */
export function historyPush(url: string): HistoryEffect {
  return { t: "history", url, mode: "push" };
}

/** Replace the current browser history URL. */
export function historyReplace(url: string): HistoryEffect {
  return { t: "history", url, mode: "replace" };
}

/** Write a value to session or local storage. */
export function storageSet(
  area: "session" | "local",
  key: string,
  value: string,
): StorageEffect {
  return { t: "storage", area, op: "set", key, value };
}

/** Remove a value from session or local storage. */
export function storageRemove(
  area: "session" | "local",
  key: string,
): StorageEffect {
  return { t: "storage", area, op: "remove", key };
}

/** Emit a custom DOM event from the island root. */
export function emitEvent(name: string, detail?: unknown): EmitEffect {
  return detail === undefined
    ? { t: "emit", name }
    : { t: "emit", name, detail };
}

/** Publish a value on a cross-island channel for any subscribed island. */
export function broadcast(name: string, detail?: unknown): BroadcastEffect {
  return detail === undefined
    ? { t: "broadcast", name }
    : { t: "broadcast", name, detail };
}
