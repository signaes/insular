/**
 * Island runtime: mount, update, and render Elm-like programs on the client.
 *
 * @module
 */

import { patch, patchChildren } from "./diffpatch.ts";
import type { VNode } from "./vdom.ts";

/** Function used by an island to send a message to its own update loop. */
export type Send<Msg> = (msg: Msg) => void;

/** An effect or outgoing event produced by an island. */
export type IslandEvent<Msg> =
  | { readonly tag: "none" }
  | { readonly tag: "batch"; readonly events: IslandEvent<Msg>[] }
  | { readonly tag: "task"; readonly run: (send: Send<Msg>) => Promise<void> }
  | { readonly tag: "emit"; readonly name: string; readonly detail: unknown }
  | { readonly tag: "focus"; readonly selector: string };

/** A subscription that can deliver messages to an island. */
export type Listen<Msg> =
  | {
      readonly tag: "on";
      readonly event: string;
      readonly selector?: string;
      readonly msg: (event: Event) => Msg;
    }
  | { readonly tag: "interval"; readonly ms: number; readonly msg: Msg }
  | { readonly tag: "animation-frame"; readonly msg: Msg };

/** Context passed to update. */
export interface UpdateContext {
  readonly root: Element;
}

/** An island module: init, update, view, and optional subscriptions. */
export interface IslandModule<Props, Model, Msg> {
  readonly init: (props: Props, root: Element) => [Model, IslandEvent<Msg>];
  readonly update: (
    msg: Msg,
    model: Model,
    ctx: UpdateContext,
  ) => [Model, IslandEvent<Msg>];
  readonly view: (model: Model, send: Send<Msg>) => VNode;
  readonly listen?: (model: Model) => Listen<Msg>[];
}

/** No effect. */
export function none<Msg>(): IslandEvent<Msg> {
  return { tag: "none" };
}

/** Run several events in order. */
export function batch<Msg>(events: IslandEvent<Msg>[]): IslandEvent<Msg> {
  return { tag: "batch", events };
}

/** Run an async task that can send messages. */
export function task<Msg>(
  run: (send: Send<Msg>) => Promise<void>,
): IslandEvent<Msg> {
  return { tag: "task", run };
}

/** Emit a custom DOM event from the island root. */
export function emit<Msg>(name: string, detail: unknown): IslandEvent<Msg> {
  return { tag: "emit", name, detail };
}

/** Focus an element inside the island root. */
export function focus<Msg>(selector: string): IslandEvent<Msg> {
  return { tag: "focus", selector };
}

/** Listen to a DOM event, optionally scoped by selector. */
export function on<Msg>(event: string, msg: (event: Event) => Msg): Listen<Msg>;
export function on<Msg>(
  event: string,
  selector: string,
  msg: (event: Event) => Msg,
): Listen<Msg>;
export function on<Msg>(
  event: string,
  selectorOrMsg: string | ((event: Event) => Msg),
  maybeMsg?: (event: Event) => Msg,
): Listen<Msg> {
  if (typeof selectorOrMsg === "function") {
    return { tag: "on", event, msg: selectorOrMsg };
  }

  if (typeof maybeMsg !== "function") {
    throw new TypeError("on(event, selector, msg) requires a msg function");
  }

  return { tag: "on", event, selector: selectorOrMsg, msg: maybeMsg };
}

/** Listen on an interval. */
export function interval<Msg>(ms: number, msg: Msg): Listen<Msg> {
  return { tag: "interval", ms, msg };
}

/** Listen on animation frames. */
export function animationFrame<Msg>(msg: Msg): Listen<Msg> {
  return { tag: "animation-frame", msg };
}

type Handle =
  | { readonly tag: "interval"; readonly id: ReturnType<typeof setInterval> }
  | { readonly tag: "cleanup"; readonly fn: () => void };

interface IslandState<Model, Msg> {
  model: Model;
  prevView: VNode;
  listeners: Listen<Msg>[];
  handles: Handle[];
}

function viewList(view: VNode, componentRoot: boolean): VNode[] {
  if (view == null) {
    return [];
  }

  const composite = view.kind === "element" || view.kind === "fragment";

  return componentRoot && composite ? view.children : [view];
}

/**
 * Mount an island onto a DOM root.
 *
 * @param module - Island module to mount.
 * @param root - DOM element with `data-insular-island`.
 * @param props - Props deserialized from `data-insular-props`.
 * @param doc - Document to use for DOM creation.
 */
export function createIsland<Props, Model, Msg>(
  module: IslandModule<Props, Model, Msg>,
  root: Element,
  props: Props,
  doc: Document = document,
): void {
  const [model, initEvent] = module.init(props, root);

  const state: IslandState<Model, Msg> = {
    model,
    prevView: null,
    listeners: [],
    handles: [],
  };

  const send: Send<Msg> = (msg) => {
    const [newModel, event] = module.update(msg, state.model, { root });

    state.model = newModel;
    render();
    runIslandEvent(event, send, root);
    refreshListeners();
  };

  const isComponentRoot = root.hasAttribute("data-insular-component");

  const fillComponentRootIfEmpty = (view: VNode) => {
    if (root.firstChild) {
      return;
    }

    patchChildren(root, viewList(view, true), [], doc);
  };

  const render = () => {
    const view = module.view(state.model, send);

    if (isComponentRoot && state.prevView === null) {
      fillComponentRootIfEmpty(view);
      state.prevView = view;
      root.dispatchEvent(new CustomEvent("insular:render", { bubbles: true }));

      return;
    }

    if (
      isComponentRoot &&
      view?.kind === "element" &&
      state.prevView?.kind === "element"
    ) {
      patch(root, view, state.prevView, doc);
    } else {
      patchChildren(
        root,
        viewList(view, isComponentRoot),
        viewList(state.prevView, isComponentRoot),
        doc,
      );
    }

    state.prevView = view;
    root.dispatchEvent(new CustomEvent("insular:render", { bubbles: true }));
  };

  const refreshListeners = () => {
    for (const handle of state.handles) {
      if (handle.tag === "interval") {
        clearInterval(handle.id);
      } else {
        handle.fn();
      }
    }

    state.handles = [];
    state.listeners = module.listen?.(state.model) ?? [];

    for (const listen of state.listeners) {
      if (listen.tag === "on") {
        const handler = (event: Event) => {
          if (listen.selector) {
            const target = event.target as Element | null;

            if (!target || !target.matches(listen.selector)) {
              return;
            }
          }

          send(listen.msg(event));
        };

        root.addEventListener(listen.event, handler);
        state.handles.push({
          tag: "cleanup",
          fn: () => root.removeEventListener(listen.event, handler),
        });
        continue;
      }

      if (listen.tag === "interval") {
        const id = setInterval(() => send(listen.msg), listen.ms);
        state.handles.push({ tag: "interval", id });
        continue;
      }

      if (listen.tag === "animation-frame") {
        let active = true;

        const loop = () => {
          if (!active) {
            return;
          }

          send(listen.msg);
          requestAnimationFrame(loop);
        };

        requestAnimationFrame(loop);
        state.handles.push({
          tag: "cleanup",
          fn: () => {
            active = false;
          },
        });
      }
    }
  };

  render();
  runIslandEvent(initEvent, send, root);
  refreshListeners();
}

function runIslandEvent<Msg>(
  event: IslandEvent<Msg>,
  send: Send<Msg>,
  root: Element,
): void {
  switch (event.tag) {
    case "none":
      break;

    case "batch":
      for (const child of event.events) {
        runIslandEvent(child, send, root);
      }
      break;

    case "task":
      event.run(send).catch((error) => {
        console.error("island task failed:", error);
      });
      break;

    case "emit": {
      root.dispatchEvent(new CustomEvent(event.name, { detail: event.detail }));
      break;
    }

    case "focus": {
      const target = root.querySelector(event.selector);

      if (target instanceof HTMLElement) {
        target.focus();
      }

      break;
    }
  }
}

/** Error produced while parsing external island props JSON. */
export interface IslandPropsParseError {
  /** Whether the input was malformed JSON or had an invalid shape. */
  readonly kind: "syntax" | "shape";

  /** Human-readable summary of all problems. */
  readonly message: string;

  /** Individual findings in stable order. */
  readonly problems: readonly string[];
}

/** Discriminated result returned by {@link parseIslandProps}. */
export type IslandPropsParseResult =
  | { readonly ok: true; readonly value: Record<string, unknown> }
  | { readonly ok: false; readonly error: IslandPropsParseError };

function isJsonObject(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

/** Parse an island `data-insular-props` attribute into a validated object. */
export function parseIslandProps(raw: string | null): IslandPropsParseResult {
  if (raw === null || raw === "") {
    return { ok: true, value: {} };
  }

  let parsed: unknown;

  try {
    parsed = JSON.parse(raw);
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error);

    return {
      ok: false,
      error: { kind: "syntax", message, problems: [message] },
    };
  }

  if (!isJsonObject(parsed)) {
    const problem = "island props must be a JSON object";

    return {
      ok: false,
      error: { kind: "shape", message: problem, problems: [problem] },
    };
  }

  return { ok: true, value: parsed };
}

/** Set of island roots that have already been mounted. */
const mounted = new WeakSet<Element>();

async function mountOne(
  root: Element,
  doc: Document,
  base: string,
): Promise<void> {
  const name = root.getAttribute("data-insular-island");

  if (!name) {
    return;
  }

  const props = parseIslandProps(root.getAttribute("data-insular-props"));

  if (!props.ok) {
    console.error(
      `insular: invalid props for island "${name}": ${props.error.message}`,
    );
    return;
  }

  const mod = await import(/* @vite-ignore */ `${base}${name}.js`);

  createIsland(mod.default, root, props.value, doc);
  mounted.add(root);
}

/**
 * Scan a document and mount every `[data-insular-island]` root.
 *
 * @param scope - Parent node to scan.
 * @param doc - Document to use for queries.
 * @param base - URL prefix for island module assets, ending with `/`.
 */
export async function mountAll(
  scope: ParentNode = document,
  doc: Document = document,
  base: string = "/islands/",
): Promise<void> {
  for (const root of scope.querySelectorAll("[data-insular-island]")) {
    if (mounted.has(root) || hasIslandAncestor(root)) {
      continue;
    }

    await mountOne(root, doc, base);
  }
}

function hasIslandAncestor(root: Element): boolean {
  const parent = root.parentElement;

  return Boolean(parent?.closest?.("[data-insular-island]"));
}

/**
 * Mount only `[data-insular-island]` roots inside `scope` that are not already
 * mounted. Useful after salt bridge swaps inject new islands into the page.
 */
export function mountNew(
  scope: ParentNode = document,
  doc: Document = document,
  base: string = "/islands/",
): Promise<void> {
  return mountAll(scope, doc, base);
}

function defaultBase(): string {
  try {
    return new URL(".", import.meta.url).href;
  } catch {
    return "/islands/";
  }
}

function listenForNewIslands(): void {
  document.addEventListener("insular:render", (event) => {
    const target = event.target;

    if (!target || !("querySelectorAll" in target)) {
      return;
    }

    mountNew(target as ParentNode, document, defaultBase()).catch((error) => {
      console.error("insular: failed to mount new islands:", error);
    });
  });
}

if (typeof document !== "undefined") {
  listenForNewIslands();
}
