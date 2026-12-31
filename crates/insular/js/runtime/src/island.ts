/**
 * Island runtime: mount, update, and render Elm-like programs on the client.
 *
 * @module
 */

import { submitBridge, updateHistoryUrl } from "./bridge.ts";
import type { BridgeSubmitOptions } from "./bridge.ts";
import { publish } from "./channel.ts";
import { patch, patchChildren } from "./diffpatch.ts";
import type { BridgeCommand } from "./events.ts";
import { prefersReducedMotion } from "./focus.ts";
import type { VNode } from "./vdom.ts";

/** Function used by an island to send a message to its own update loop. */
export type Send<Msg> = (msg: Msg) => void;

/** An effect or outgoing event produced by an island. */
export type IslandEvent<Msg> =
  | { readonly tag: "none" }
  | { readonly tag: "batch"; readonly events: IslandEvent<Msg>[] }
  | { readonly tag: "task"; readonly run: (send: Send<Msg>) => Promise<void> }
  | { readonly tag: "emit"; readonly name: string; readonly detail: unknown }
  | {
      readonly tag: "focus";
      readonly selector: string;
      readonly select?: boolean;
    }
  | {
      readonly tag: "scrollIntoView";
      readonly selector: string;
      readonly block?: "center";
    }
  | { readonly tag: "after"; readonly ms: number; readonly msg: Msg }
  | {
      readonly tag: "animationend";
      readonly selector: string;
      readonly msg: Msg;
    }
  | {
      readonly tag: "request";
      readonly url: string;
      readonly method?: "GET" | "POST";
      readonly form?: string;
      readonly target: string;
      readonly swap: string;
      readonly history: "push" | "replace" | "none";
      readonly done?: Msg;
      readonly fail?: Msg;
    }
  | {
      readonly tag: "history";
      readonly url: string;
      readonly mode: "push" | "replace";
    }
  | {
      readonly tag: "storage";
      readonly area: "session" | "local";
      readonly op: "set" | "remove";
      readonly key: string;
      readonly value?: string;
    }
  | {
      readonly tag: "broadcast";
      readonly name: string;
      readonly detail: unknown;
    };

/** A subscription that can deliver messages to an island. */
export type Listen<Msg> =
  | {
      readonly tag: "on";
      readonly event: string;
      readonly selector?: string;
      readonly closest?: boolean;
      readonly capture?: boolean;
      readonly msg: (event: Event) => Msg;
    }
  | { readonly tag: "interval"; readonly ms: number; readonly msg: Msg }
  | { readonly tag: "animation-frame"; readonly msg: Msg };

/** Context passed to update. */
export interface UpdateContext {
  readonly root: Element;
}

/** An island module: init, update, view, optional subscriptions and hooks. */
export interface IslandModule<Props, Model, Msg> {
  readonly init: (props: Props, root: Element) => [Model, IslandEvent<Msg>];
  readonly update: (
    msg: Msg,
    model: Model,
    ctx: UpdateContext,
  ) => [Model, IslandEvent<Msg>];
  readonly view: (model: Model, send: Send<Msg>) => VNode;
  readonly listen?: (model: Model) => Listen<Msg>[];
  readonly mounted?: (
    model: Model,
    root: Element,
    send: Send<Msg>,
  ) => void | (() => void);
  readonly updated?: (
    model: Model,
    previous: Model,
    root: Element,
    send: Send<Msg>,
  ) => void | (() => void);
  readonly unmounted?: (model: Model, root: Element, send: Send<Msg>) => void;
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

/** Runtime services passed to {@link runIslandEvent}. */
export interface EventRuntime<Msg> {
  readonly root: Element;
  readonly doc: Document;
  readonly send: Send<Msg>;
  readonly onCleanup: (cleanup: () => void) => void;
}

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
 * @returns Cleanup function detaching listeners and pending effect
 *   timers/listeners.
 */
export function createIsland<Props, Model, Msg>(
  module: IslandModule<Props, Model, Msg>,
  root: Element,
  props: Props,
  doc: Document = document,
): () => void {
  const [model, initEvent] = module.init(props, root);

  const state: IslandState<Model, Msg> = {
    model,
    prevView: null,
    listeners: [],
    handles: [],
  };
  const pendingCleanups: (() => void)[] = [];
  let destroyed = false;
  let runtime: EventRuntime<Msg>;
  let mountCleanup: (() => void) | null = null;
  let updateCleanup: (() => void) | null = null;

  const clearPending = () => {
    for (const cleanup of pendingCleanups.splice(0)) {
      cleanup();
    }
  };

  const runCleanup = (cleanup: (() => void) | null) => {
    if (cleanup) {
      cleanup();
    }
  };

  const send: Send<Msg> = (msg) => {
    if (destroyed) {
      return;
    }

    clearPending();
    const previousModel = state.model;
    const [newModel, event] = module.update(msg, state.model, { root });

    state.model = newModel;
    render();

    if (newModel !== previousModel) {
      runCleanup(updateCleanup);
      updateCleanup = null;
      const lifecycleCleanup = module.updated?.(
        newModel,
        previousModel,
        root,
        send,
      );

      updateCleanup = lifecycleCleanup ?? null;
    }

    runIslandEvent(event, runtime);
    refreshListeners();
  };

  runtime = {
    root,
    doc,
    send,
    onCleanup: (cleanup) => {
      pendingCleanups.push(cleanup);
    },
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

  const clearHandles = () => {
    for (const handle of state.handles) {
      if (handle.tag === "interval") {
        clearInterval(handle.id);
      } else {
        handle.fn();
      }
    }

    state.handles = [];
  };

  const refreshListeners = () => {
    clearHandles();
    state.listeners = module.listen?.(state.model) ?? [];

    for (const listen of state.listeners) {
      if (listen.tag === "on") {
        const handler = (event: Event) => {
          if (!matchesListener(event.target as Element | null, listen)) {
            return;
          }

          send(listen.msg(event));
        };
        const capture = listen.capture === true;

        root.addEventListener(listen.event, handler, capture);
        state.handles.push({
          tag: "cleanup",
          fn: () => root.removeEventListener(listen.event, handler, capture),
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
  const initialCleanup = module.mounted?.(state.model, root, send);

  mountCleanup = initialCleanup ?? null;
  runIslandEvent(initEvent, runtime);
  refreshListeners();

  return () => {
    if (destroyed) {
      return;
    }

    destroyed = true;
    module.unmounted?.(state.model, root, send);
    runCleanup(updateCleanup);
    updateCleanup = null;
    runCleanup(mountCleanup);
    mountCleanup = null;
    clearPending();
    clearHandles();
    state.listeners = [];
  };
}

function matchesListener<Msg>(
  target: Element | null,
  listen: Extract<Listen<Msg>, { tag: "on" }>,
): boolean {
  if (!listen.selector) {
    return true;
  }

  if (!target) {
    return false;
  }

  try {
    if (listen.closest === true) {
      return target.closest?.(listen.selector) != null;
    }

    return target.matches?.(listen.selector) === true;
  } catch {
    return false;
  }
}

function selectTarget(target: HTMLElement): void {
  const field = target as HTMLInputElement;

  if (typeof field.select === "function") {
    field.select();
    return;
  }

  if (typeof field.setSelectionRange === "function") {
    field.setSelectionRange(0, field.value?.length ?? 0);
  }
}

interface FormFieldLike {
  readonly name?: unknown;
  readonly type?: unknown;
  readonly value?: unknown;
  readonly checked?: unknown;
  readonly disabled?: unknown;
  readonly selectedOptions?: unknown;
  readonly textContent?: unknown;
  getAttribute?(name: string): string | null;
  hasAttribute?(name: string): boolean;
}

const SKIPPED_INPUT_TYPES = new Set([
  "button",
  "submit",
  "reset",
  "image",
  "file",
]);

function stringValue(value: unknown): string | null {
  return typeof value === "string" ? value : null;
}

function fieldName(element: FormFieldLike): string | null {
  const property = stringValue(element.name);

  if (property !== null && property.length > 0) {
    return property;
  }

  return element.getAttribute?.("name") ?? null;
}

function fieldDisabled(element: FormFieldLike): boolean {
  return (
    element.disabled === true || element.hasAttribute?.("disabled") === true
  );
}

function inputFieldValue(element: FormFieldLike): string | null {
  const type = (
    stringValue(element.type) ??
    element.getAttribute?.("type") ??
    "text"
  ).toLowerCase();

  if (SKIPPED_INPUT_TYPES.has(type)) {
    return null;
  }

  if (type === "checkbox" || type === "radio") {
    const checked =
      typeof element.checked === "boolean"
        ? element.checked
        : element.hasAttribute?.("checked") === true;

    if (!checked) {
      return null;
    }

    return (
      stringValue(element.value) ?? element.getAttribute?.("value") ?? "on"
    );
  }

  return stringValue(element.value) ?? element.getAttribute?.("value") ?? "";
}

function selectFieldValue(element: FormFieldLike): string {
  const property = stringValue(element.value);

  if (property !== null) {
    return property;
  }

  const selected = element.selectedOptions;

  if (
    selected &&
    typeof selected === "object" &&
    "length" in selected &&
    (selected as ArrayLike<unknown>).length > 0
  ) {
    const first = (
      selected as ArrayLike<{
        readonly value?: unknown;
        readonly textContent?: unknown;
      }>
    )[0];
    const value = stringValue(first.value);

    if (value !== null) {
      return value;
    }

    const text = stringValue(first.textContent);

    if (text !== null) {
      return text;
    }
  }

  return element.getAttribute?.("value") ?? "";
}

function textareaFieldValue(element: FormFieldLike): string {
  return stringValue(element.value) ?? stringValue(element.textContent) ?? "";
}

function readFormFields(
  doc: Document,
  selector: string,
): Record<string, string> | undefined {
  const form = doc.querySelector(selector);

  if (!form) {
    return undefined;
  }

  const data: Record<string, string> = {};

  for (const tag of ["input", "select", "textarea"]) {
    for (const node of Array.from(form.querySelectorAll(tag))) {
      const element = node as unknown as FormFieldLike;

      if (typeof element.getAttribute !== "function") {
        continue;
      }

      const name = fieldName(element);

      if (!name || fieldDisabled(element)) {
        continue;
      }

      const value =
        tag === "input"
          ? inputFieldValue(element)
          : tag === "select"
            ? selectFieldValue(element)
            : textareaFieldValue(element);

      if (value !== null) {
        data[name] = value;
      }
    }
  }

  return data;
}

function storageArea(doc: Document, area: "local" | "session"): Storage | null {
  const view = doc.defaultView as unknown as {
    localStorage?: Storage;
    sessionStorage?: Storage;
  } | null;

  return view?.[area === "local" ? "localStorage" : "sessionStorage"] ?? null;
}

/**
 * Execute an island effect against the island root.
 *
 * One executor serves both mount paths: `createIsland` (static island modules)
 * and `mountTsxComponent` (host-rendered TSX components).
 */
export function runIslandEvent<Msg>(
  event: IslandEvent<Msg>,
  runtime: EventRuntime<Msg>,
): void {
  switch (event.tag) {
    case "none":
      break;

    case "batch":
      for (const child of event.events) {
        runIslandEvent(child, runtime);
      }
      break;

    case "task":
      event.run(runtime.send).catch((error) => {
        console.error("island task failed:", error);
      });
      break;

    case "emit":
      runtime.root.dispatchEvent(
        new CustomEvent(event.name, { detail: event.detail }),
      );
      break;

    case "focus": {
      const target = runtime.root.querySelector(event.selector);

      if (!(target instanceof HTMLElement)) {
        break;
      }

      target.focus();

      if (event.select) {
        selectTarget(target);
      }

      break;
    }

    case "scrollIntoView": {
      const target = runtime.root.querySelector(event.selector) as
        | (Element & {
            scrollIntoView?: (options: {
              block: string;
              behavior: string;
            }) => void;
          })
        | null;

      if (!target || typeof target.scrollIntoView !== "function") {
        break;
      }

      const behavior = prefersReducedMotion(runtime.doc) ? "auto" : "smooth";
      target.scrollIntoView({ block: event.block ?? "center", behavior });
      break;
    }

    case "after": {
      if (prefersReducedMotion(runtime.doc)) {
        runtime.send(event.msg);
        break;
      }

      const id = setTimeout(() => runtime.send(event.msg), event.ms);
      runtime.onCleanup(() => clearTimeout(id));
      break;
    }

    case "animationend": {
      if (prefersReducedMotion(runtime.doc)) {
        runtime.send(event.msg);
        break;
      }

      const target = runtime.root.querySelector(event.selector);

      if (!target) {
        break;
      }

      const listener = () => {
        target.removeEventListener("animationend", listener);
        runtime.send(event.msg);
      };

      target.addEventListener("animationend", listener);
      runtime.onCleanup(() =>
        target.removeEventListener("animationend", listener),
      );
      break;
    }

    case "request": {
      const data = event.form
        ? readFormFields(runtime.doc, event.form)
        : undefined;
      const command: BridgeCommand = {
        target: event.target,
        swap: event.swap,
        history: event.history,
        url: event.url,
      };
      const options: BridgeSubmitOptions = {
        doc: runtime.doc,
        history: event.history,
        ...(event.method ? { method: event.method } : {}),
        ...(data ? { data } : {}),
      };

      void submitBridge(command, options).then((ok) => {
        const follow = ok ? event.done : event.fail;

        if (follow !== undefined) {
          runtime.send(follow);
        }
      });
      break;
    }

    case "history":
      updateHistoryUrl(runtime.doc, event.url, event.mode);
      break;

    case "storage": {
      const store = storageArea(runtime.doc, event.area);

      if (!store) {
        break;
      }

      try {
        if (event.op === "set") {
          store.setItem(event.key, event.value ?? "");
        } else {
          store.removeItem(event.key);
        }
      } catch (error) {
        console.error("island storage failed:", error);
      }

      break;
    }

    case "broadcast":
      publish(event.name, event.detail);
      break;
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
