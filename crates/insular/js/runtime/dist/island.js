/**
* Island runtime: mount, update, and render Elm-like programs on the client.
*
* @module
*/
import { submitBridge, updateHistoryUrl } from "./bridge.js";
import { publish } from "./channel.js";
import { patch, patchChildren } from "./diffpatch.js";
import { flatten } from "./vdom.js";
import { prefersReducedMotion } from "./focus.js";
/** No effect. */
export function none() {
  return { tag: "none" };
}
/** Run several events in order. */
export function batch(events) {
  return {
    tag: "batch",
    events
  };
}
/** Run an async task that can send messages. */
export function task(run) {
  return {
    tag: "task",
    run
  };
}
/** Emit a custom DOM event from the island root. */
export function emit(name, detail) {
  return {
    tag: "emit",
    name,
    detail
  };
}
/** Focus an element inside the island root. */
export function focus(selector) {
  return {
    tag: "focus",
    selector
  };
}
export function on(event, selectorOrMsg, maybeMsg) {
  if (typeof selectorOrMsg === "function") {
    return {
      tag: "on",
      event,
      msg: selectorOrMsg
    };
  }
  if (typeof maybeMsg !== "function") {
    throw new TypeError("on(event, selector, msg) requires a msg function");
  }
  return {
    tag: "on",
    event,
    selector: selectorOrMsg,
    msg: maybeMsg
  };
}
/** Listen on an interval. */
export function interval(ms, msg) {
  return {
    tag: "interval",
    ms,
    msg
  };
}
/** Listen on animation frames. */
export function animationFrame(msg) {
  return {
    tag: "animation-frame",
    msg
  };
}
function viewList(view, componentRoot) {
  if (view == null) {
    return [];
  }
  const composite = view.kind === "element" || view.kind === "fragment";
  return componentRoot && composite ? view.children : [view];
}
function elementHost(root, doc) {
  const isComponentRoot = root.hasAttribute("data-insular-component");
  return {
    apiRoot: root,
    initial(view) {
      if (isComponentRoot) {
        if (!root.firstChild) {
          patchChildren(root, viewList(view, true), [], doc);
        }
        return;
      }
      patchChildren(root, viewList(view, false), [], doc);
    },
    update(view, previous) {
      if (isComponentRoot && view?.kind === "element" && previous?.kind === "element") {
        patch(root, view, previous, doc);
        return;
      }
      patchChildren(root, viewList(view, isComponentRoot), viewList(previous, isComponentRoot), doc);
    },
    dispatchRender() {
      root.dispatchEvent(new CustomEvent("insular:render", { bubbles: true }));
    }
  };
}
const ISLAND_RANGE_START = "insular-island";
const ISLAND_RANGE_END = "/insular-island";
export function rangeNodes(start, end) {
  const parent = start.parentNode;
  if (!parent) {
    return [];
  }
  const children = Array.from(parent.childNodes);
  const startIndex = children.indexOf(start);
  const endIndex = children.indexOf(end);
  if (startIndex < 0 || endIndex <= startIndex) {
    return [];
  }
  return children.slice(startIndex + 1, endIndex);
}
function rangeElements(start, end) {
  return rangeNodes(start, end).filter((node) => node.nodeType === 1);
}
function rangeContains(start, end, target) {
  if (!target) {
    return false;
  }
  const nodes = rangeNodes(start, end);
  let node = target;
  while (node) {
    if (nodes.includes(node)) {
      return true;
    }
    node = node.parentNode ?? null;
  }
  return false;
}
function rangeFirstElement(start, end) {
  return rangeElements(start, end)[0] ?? null;
}
function normalizeCapture(options) {
  if (typeof options === "boolean") {
    return options;
  }
  return Boolean(options?.capture);
}
export function createRangeRoot(start, end, parent) {
  const listeners = [];
  const adapter = {
    get firstChild() {
      return rangeNodes(start, end)[0] ?? null;
    },
    querySelector(selector) {
      for (const element of rangeElements(start, end)) {
        if (element.matches?.(selector)) {
          return element;
        }
        const found = element.querySelector?.(selector);
        if (found) {
          return found;
        }
      }
      return null;
    },
    querySelectorAll(selector) {
      const found = [];
      for (const element of rangeElements(start, end)) {
        if (element.matches?.(selector)) {
          found.push(element);
        }
        found.push(...Array.from(element.querySelectorAll?.(selector) ?? []));
      }
      return found;
    },
    getAttribute(name) {
      for (const element of rangeElements(start, end)) {
        const value = element.getAttribute(name);
        if (value !== null) {
          return value;
        }
      }
      return null;
    },
    hasAttribute(name) {
      return rangeElements(start, end).some((element) => element.hasAttribute(name));
    },
    setAttribute(name, value) {
      rangeElements(start, end)[0]?.setAttribute(name, value);
    },
    contains(node) {
      return rangeContains(start, end, node);
    },
    addEventListener(type, handler, options) {
      const capture = normalizeCapture(options);
      const wrapper = (event) => {
        if (!rangeContains(start, end, event.target)) {
          return;
        }
        if (typeof handler === "function") {
          handler(event);
          return;
        }
        const object = handler;
        if (object && typeof object.handleEvent === "function") {
          object.handleEvent(event);
        }
      };
      parent.addEventListener(type, wrapper, capture);
      listeners.push({
        type,
        handler,
        capture,
        wrapper
      });
    },
    removeEventListener(type, handler, options) {
      const capture = normalizeCapture(options);
      const index = listeners.findIndex((entry) => entry.type === type && entry.handler === handler && entry.capture === capture);
      if (index < 0) {
        return;
      }
      const [entry] = listeners.splice(index, 1);
      parent.removeEventListener(entry.type, entry.wrapper, entry.capture);
    },
    dispatchEvent(event) {
      const target = event.bubbles ? rangeFirstElement(start, end) ?? parent : parent;
      return target.dispatchEvent(event);
    }
  };
  return adapter;
}
function rangeHost(start, end, doc) {
  const parent = start.parentNode;
  if (!parent || parent.nodeType !== 1) {
    return null;
  }
  const parentElement = parent;
  const apiRoot = createRangeRoot(start, end, parentElement);
  return {
    apiRoot,
    initial(view) {
      if (rangeNodes(start, end).length > 0) {
        return;
      }
      patchChildren(parentElement, flatten(view ? [view] : []), [], doc, {
        start,
        end
      });
    },
    update(view, previous) {
      patchChildren(parentElement, flatten(view ? [view] : []), flatten(previous ? [previous] : []), doc, {
        start,
        end
      });
    },
    dispatchRender() {
      apiRoot.dispatchEvent(new CustomEvent("insular:render", { bubbles: true }));
    }
  };
}
function createIslandWithHost(module, props, doc, host) {
  const root = host.apiRoot;
  const [model, initEvent] = module.init(props, root);
  const state = {
    model,
    prevView: null,
    listeners: [],
    handles: []
  };
  const pendingCleanups = [];
  let destroyed = false;
  let runtime;
  let mountCleanup = null;
  let updateCleanup = null;
  const clearPending = () => {
    for (const cleanup of pendingCleanups.splice(0)) {
      cleanup();
    }
  };
  const runCleanup = (cleanup) => {
    if (cleanup) {
      cleanup();
    }
  };
  const send = (msg) => {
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
      const lifecycleCleanup = module.updated?.(newModel, previousModel, root, send);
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
    }
  };
  const render = () => {
    const view = module.view(state.model, send);
    if (state.prevView === null) {
      host.initial(view);
    } else {
      host.update(view, state.prevView);
    }
    state.prevView = view;
    host.dispatchRender();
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
        const handler = (event) => {
          if (!matchesListener(event.target, listen)) {
            return;
          }
          send(listen.msg(event));
        };
        const capture = listen.capture === true;
        root.addEventListener(listen.event, handler, capture);
        state.handles.push({
          tag: "cleanup",
          fn: () => root.removeEventListener(listen.event, handler, capture)
        });
        continue;
      }
      if (listen.tag === "interval") {
        const id = setInterval(() => send(listen.msg), listen.ms);
        state.handles.push({
          tag: "interval",
          id
        });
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
          }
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
export function createIsland(module, root, props, doc = document) {
  return createIslandWithHost(module, props, doc, elementHost(root, doc));
}
/**
* Mount a wrapper-free multi-root island over the sibling range between two
* `<!--insular-island-->` / `<!--/insular-island-->` comment markers.
*/
export function createIslandRange(module, start, end, props, doc = document) {
  const host = rangeHost(start, end, doc);
  if (!host) {
    return () => {};
  }
  return createIslandWithHost(module, props, doc, host);
}
function matchesListener(target, listen) {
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
function selectTarget(target) {
  const field = target;
  if (typeof field.select === "function") {
    field.select();
    return;
  }
  if (typeof field.setSelectionRange === "function") {
    field.setSelectionRange(0, field.value?.length ?? 0);
  }
}
const SKIPPED_INPUT_TYPES = new Set([
  "button",
  "submit",
  "reset",
  "image",
  "file"
]);
function stringValue(value) {
  return typeof value === "string" ? value : null;
}
function fieldName(element) {
  const property = stringValue(element.name);
  if (property !== null && property.length > 0) {
    return property;
  }
  return element.getAttribute?.("name") ?? null;
}
function fieldDisabled(element) {
  return element.disabled === true || element.hasAttribute?.("disabled") === true;
}
function inputFieldValue(element) {
  const type = (stringValue(element.type) ?? element.getAttribute?.("type") ?? "text").toLowerCase();
  if (SKIPPED_INPUT_TYPES.has(type)) {
    return null;
  }
  if (type === "checkbox" || type === "radio") {
    const checked = typeof element.checked === "boolean" ? element.checked : element.hasAttribute?.("checked") === true;
    if (!checked) {
      return null;
    }
    return stringValue(element.value) ?? element.getAttribute?.("value") ?? "on";
  }
  return stringValue(element.value) ?? element.getAttribute?.("value") ?? "";
}
function selectFieldValue(element) {
  const property = stringValue(element.value);
  if (property !== null) {
    return property;
  }
  const selected = element.selectedOptions;
  if (selected && typeof selected === "object" && "length" in selected && selected.length > 0) {
    const first = selected[0];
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
function textareaFieldValue(element) {
  return stringValue(element.value) ?? stringValue(element.textContent) ?? "";
}
function readFormFields(doc, selector) {
  const form = doc.querySelector(selector);
  if (!form) {
    return undefined;
  }
  const data = {};
  for (const tag of [
    "input",
    "select",
    "textarea"
  ]) {
    for (const node of Array.from(form.querySelectorAll(tag))) {
      const element = node;
      if (typeof element.getAttribute !== "function") {
        continue;
      }
      const name = fieldName(element);
      if (!name || fieldDisabled(element)) {
        continue;
      }
      const value = tag === "input" ? inputFieldValue(element) : tag === "select" ? selectFieldValue(element) : textareaFieldValue(element);
      if (value !== null) {
        data[name] = value;
      }
    }
  }
  return data;
}
function storageArea(doc, area) {
  const view = doc.defaultView;
  return view?.[area === "local" ? "localStorage" : "sessionStorage"] ?? null;
}
/**
* Execute an island effect against the island root.
*
* One executor serves both mount paths: `createIsland` (static island modules)
* and `mountTsxComponent` (host-rendered TSX components).
*/
export function runIslandEvent(event, runtime) {
  switch (event.tag) {
    case "none": break;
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
      runtime.root.dispatchEvent(new CustomEvent(event.name, { detail: event.detail }));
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
      const target = runtime.root.querySelector(event.selector);
      if (!target || typeof target.scrollIntoView !== "function") {
        break;
      }
      const behavior = prefersReducedMotion(runtime.doc) ? "auto" : "smooth";
      target.scrollIntoView({
        block: event.block ?? "center",
        behavior
      });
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
      runtime.onCleanup(() => target.removeEventListener("animationend", listener));
      break;
    }
    case "request": {
      const data = event.form ? readFormFields(runtime.doc, event.form) : undefined;
      const command = {
        target: event.target,
        swap: event.swap,
        history: event.history,
        url: event.url
      };
      const options = {
        doc: runtime.doc,
        history: event.history,
        ...event.method ? { method: event.method } : {},
        ...data ? { data } : {}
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
function isJsonObject(value) {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}
/** Parse an island `data-insular-props` attribute into a validated object. */
export function parseIslandProps(raw) {
  if (raw === null || raw === "") {
    return {
      ok: true,
      value: {}
    };
  }
  let parsed;
  try {
    parsed = JSON.parse(raw);
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error);
    return {
      ok: false,
      error: {
        kind: "syntax",
        message,
        problems: [message]
      }
    };
  }
  if (!isJsonObject(parsed)) {
    const problem = "island props must be a JSON object";
    return {
      ok: false,
      error: {
        kind: "shape",
        message: problem,
        problems: [problem]
      }
    };
  }
  return {
    ok: true,
    value: parsed
  };
}
/** Set of island roots that have already been mounted. */
const mounted = new WeakSet();
export function collectIslandRanges(scope) {
  const groups = [];
  const stack = [];
  const candidates = scope;
  const rootNode = candidates.body ?? scope;
  const visit = (node) => {
    const children = Array.from(node.childNodes ?? []);
    for (const child of children) {
      if (child.nodeType === 8) {
        const data = child.data ?? "";
        if (data === ISLAND_RANGE_START) {
          stack.push(child);
          continue;
        }
        if (data === ISLAND_RANGE_END && stack.length > 0) {
          const start = stack.pop();
          if (start.parentNode !== child.parentNode) {
            continue;
          }
          const roots = rangeNodes(start, child).filter((item) => item.nodeType === 1 && item.getAttribute("data-insular-island") !== "");
          const first = roots[0];
          if (!first) {
            continue;
          }
          const name = first.getAttribute("data-insular-island");
          if (!name) {
            continue;
          }
          groups.push({
            start,
            end: child,
            roots,
            name,
            props: first.getAttribute("data-insular-props")
          });
        }
        continue;
      }
      if (child.nodeType === 1) {
        visit(child);
      }
    }
  };
  visit(rootNode);
  return groups;
}
const mountedRanges = new WeakSet();
async function mountRangeOne(group, doc, base) {
  if (mountedRanges.has(group.start)) {
    return;
  }
  mountedRanges.add(group.start);
  for (const root of group.roots) {
    mounted.add(root);
  }
  const props = parseIslandProps(group.props);
  if (!props.ok) {
    console.error(`insular: invalid props for island "${group.name}": ${props.error.message}`);
    return;
  }
  const mod = await import(
    /* @vite-ignore */
    `${base}${group.name}.js`
);
  createIslandRange(mod.default, group.start, group.end, props.value, doc);
}
async function mountOne(root, doc, base) {
  const name = root.getAttribute("data-insular-island");
  if (!name) {
    return;
  }
  const props = parseIslandProps(root.getAttribute("data-insular-props"));
  if (!props.ok) {
    console.error(`insular: invalid props for island "${name}": ${props.error.message}`);
    return;
  }
  const mod = await import(
    /* @vite-ignore */
    `${base}${name}.js`
);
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
export async function mountAll(scope = document, doc = document, base = "/islands/") {
  for (const group of collectIslandRanges(scope)) {
    await mountRangeOne(group, doc, base);
  }
  for (const root of scope.querySelectorAll("[data-insular-island]")) {
    if (mounted.has(root) || hasIslandAncestor(root)) {
      continue;
    }
    await mountOne(root, doc, base);
  }
}
function hasIslandAncestor(root) {
  const parent = root.parentElement;
  return Boolean(parent?.closest?.("[data-insular-island]"));
}
/**
* Mount only `[data-insular-island]` roots inside `scope` that are not already
* mounted. Useful after salt bridge swaps inject new islands into the page.
*/
export function mountNew(scope = document, doc = document, base = "/islands/") {
  return mountAll(scope, doc, base);
}
function defaultBase() {
  try {
    return new URL(".", import.meta.url).href;
  } catch {
    return "/islands/";
  }
}
function listenForNewIslands() {
  document.addEventListener("insular:render", (event) => {
    const target = event.target;
    if (!target || !("querySelectorAll" in target)) {
      return;
    }
    mountNew(target, document, defaultBase()).catch((error) => {
      console.error("insular: failed to mount new islands:", error);
    });
  });
}
if (typeof document !== "undefined") {
  listenForNewIslands();
}
