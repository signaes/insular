/**
* Island runtime: mount, update, and render Elm-like programs on the client.
*
* @module
*/
import { patch, patchChildren } from "./diffpatch.js";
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
/**
* Mount an island onto a DOM root.
*
* @param module - Island module to mount.
* @param root - DOM element with `data-insular-island`.
* @param props - Props deserialized from `data-insular-props`.
* @param doc - Document to use for DOM creation.
*/
export function createIsland(module, root, props, doc = document) {
  const [model, initEvent] = module.init(props, root);
  const state = {
    model,
    prevView: null,
    listeners: [],
    handles: []
  };
  const send = (msg) => {
    const [newModel, event] = module.update(msg, state.model, { root });
    state.model = newModel;
    render();
    runIslandEvent(event, send, root);
    refreshListeners();
  };
  const isComponentRoot = root.hasAttribute("data-insular-component");
  const fillComponentRootIfEmpty = (view) => {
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
    if (isComponentRoot && view?.kind === "element" && state.prevView?.kind === "element") {
      patch(root, view, state.prevView, doc);
    } else {
      patchChildren(root, viewList(view, isComponentRoot), viewList(state.prevView, isComponentRoot), doc);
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
        const handler = (event) => {
          if (listen.selector) {
            const target = event.target;
            if (!target || !target.matches(listen.selector)) {
              return;
            }
          }
          send(listen.msg(event));
        };
        root.addEventListener(listen.event, handler);
        state.handles.push({
          tag: "cleanup",
          fn: () => root.removeEventListener(listen.event, handler)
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
  runIslandEvent(initEvent, send, root);
  refreshListeners();
}
function runIslandEvent(event, send, root) {
  switch (event.tag) {
    case "none": break;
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
