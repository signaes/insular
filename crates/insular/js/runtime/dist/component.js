/**
* Runtime for TSX-authored island components: mount, dispatch salt actions to
* transitions, emit bridge commands, preserve focus through patches and report
* hydration mismatches.
*
* @module
*/
import { create, patchChildren } from "./diffpatch.js";
import { delegateSalt } from "./events.js";
import { installFocusTrap } from "./focus.js";
import { batch, parseIslandProps, runIslandEvent } from "./island.js";
import { flatten } from "./vdom.js";
const isRecord = (value) => typeof value === "object" && value !== null && !Array.isArray(value);
export function seedIslandState(component, props) {
  const spec = component.state;
  const initial = spec ? spec.initial : null;
  if (!spec || !isRecord(props) || !Object.hasOwn(props, "state")) {
    return {
      props,
      state: initial
    };
  }
  const { state: seeded,...rest } = props;
  return {
    props: rest,
    state: seeded === undefined ? initial : seeded
  };
}
function readEffects(raw) {
  return Array.isArray(raw) ? raw : [];
}
/**
* Split a transition result into its state or bridge outcome and effects.
*
* A wrapper is recognized by its own `state` or `bridge` key; plain state
* objects therefore must not carry a top-level `state` or `bridge` key.
*/
export function transitionOutcome(result) {
  const record = result;
  const has = (key) => isRecord(result) && Object.hasOwn(record, key);
  if (has("bridge")) {
    return {
      kind: "bridge",
      bridge: record.bridge,
      effects: readEffects(record.effects)
    };
  }
  if (has("state")) {
    return {
      kind: "state",
      state: record.state,
      effects: readEffects(record.effects)
    };
  }
  return {
    kind: "state",
    state: result,
    effects: []
  };
}
function effectEvent(effect) {
  if (!isRecord(effect) || typeof effect.t !== "string") {
    return { tag: "none" };
  }
  switch (effect.t) {
    case "focus": return effect.select ? {
      tag: "focus",
      selector: effect.selector,
      select: true
    } : {
      tag: "focus",
      selector: effect.selector
    };
    case "scrollIntoView": return effect.block ? {
      tag: "scrollIntoView",
      selector: effect.selector,
      block: effect.block
    } : {
      tag: "scrollIntoView",
      selector: effect.selector
    };
    case "after": return {
      tag: "after",
      ms: effect.ms,
      msg: effect.arg === undefined ? { action: effect.action } : {
        action: effect.action,
        arg: effect.arg
      }
    };
    case "animationend": return {
      tag: "animationend",
      selector: effect.selector,
      msg: { action: effect.action }
    };
    case "request": return {
      tag: "request",
      url: effect.url,
      target: effect.target,
      swap: effect.swap ?? "innerHTML",
      history: effect.history ?? "none",
      ...effect.method ? { method: effect.method } : {},
      ...effect.form ? { form: effect.form } : {},
      ...effect.onDone ? { done: { action: effect.onDone } } : {},
      ...effect.onError ? { fail: { action: effect.onError } } : {}
    };
    case "history": return {
      tag: "history",
      url: effect.url,
      mode: effect.mode
    };
    case "storage": return effect.value === undefined ? {
      tag: "storage",
      area: effect.area,
      op: effect.op,
      key: effect.key
    } : {
      tag: "storage",
      area: effect.area,
      op: effect.op,
      key: effect.key,
      value: effect.value
    };
    case "emit": return {
      tag: "emit",
      name: effect.name,
      detail: effect.detail
    };
    default: return { tag: "none" };
  }
}
/** Convert declared effects into one island event (none/batch). */
export function effectEvents(effects) {
  const events = [];
  for (const effect of effects) {
    const event = effectEvent(effect);
    if (event.tag !== "none") {
      events.push(event);
    }
  }
  if (events.length === 0) {
    return { tag: "none" };
  }
  return events.length === 1 ? events[0] : batch(events);
}
/** Convert a normalized transition outcome into its island event. */
export function transitionEvent(outcome) {
  const effects = effectEvents(outcome.effects);
  if (outcome.kind === "state") {
    return effects;
  }
  const bridge = {
    tag: "emit",
    name: "insular:bridge",
    detail: outcome.bridge
  };
  return effects.tag === "none" ? bridge : batch([bridge, effects]);
}
/** Define a typed component state spec. */
export function state() {
  return (spec) => spec;
}
/** Builder for TSX component descriptors. */
export function defineComponent(options) {
  return options;
}
function normalizeMarkup(html) {
  return html.replace(/>\s+</g, "><").replace(/\s+/g, " ").trim();
}
function nodeHtml(vnode, doc) {
  return flatten(vnode ? [vnode] : []).map((item) => {
    const node = create(item, doc);
    if (!node) {
      return "";
    }
    const element = node;
    return typeof element.outerHTML === "string" ? element.outerHTML : node.textContent ?? "";
  }).join("");
}
/** Compare client markup against server-rendered HTML markup. */
export function hydrationMismatch(serverHtml, expectedHtml) {
  if (normalizeMarkup(serverHtml) === normalizeMarkup(expectedHtml)) {
    return null;
  }
  return {
    expected: expectedHtml,
    actual: serverHtml
  };
}
/**
* Mount a TSX component descriptor onto a DOM root.
*/
export function mountTsxComponent(component, root, props, options = {}) {
  const doc = options.doc ?? document;
  let { props: userProps, state } = seedIslandState(component, props);
  let prevView = null;
  let trapCleanup = null;
  const pendingCleanups = [];
  let destroyed = false;
  let runtime;
  const clearPending = () => {
    for (const cleanup of pendingCleanups.splice(0)) {
      cleanup();
    }
  };
  const dispatch = (message) => {
    if (destroyed) {
      return;
    }
    const transition = component.transitions[message.action];
    if (!transition) {
      return;
    }
    clearPending();
    const result = transition({
      state,
      props: userProps,
      event: message.event,
      ...message.arg !== undefined ? { arg: message.arg } : {}
    });
    const outcome = transitionOutcome(result);
    if (outcome.kind === "bridge") {
      if (options.onBridge) {
        options.onBridge(outcome.bridge, message.event);
      } else {
        root.dispatchEvent(new CustomEvent("insular:bridge", {
          bubbles: true,
          detail: outcome.bridge
        }));
      }
    } else {
      state = outcome.state;
      render();
    }
    runIslandEvent(effectEvents(outcome.effects), runtime);
  };
  runtime = {
    root,
    doc,
    send: (message) => dispatch(message),
    onCleanup: (cleanup) => {
      pendingCleanups.push(cleanup);
    }
  };
  const render = () => {
    const view = component.render({
      props: userProps,
      state
    });
    if (options.hydrate && prevView === null) {
      const mismatch = hydrationMismatch(root.innerHTML ?? "", nodeHtml(view, doc));
      if (mismatch) {
        root.dispatchEvent(new CustomEvent("insular:hydration-mismatch", {
          bubbles: true,
          detail: mismatch
        }));
      } else if (root.firstChild) {
        prevView = view;
        syncFocusTrap();
        root.dispatchEvent(new CustomEvent("insular:render", { bubbles: true }));
        return;
      }
    }
    patchChildren(root, view ? [view] : [], prevView ? [prevView] : [], doc);
    prevView = view;
    syncFocusTrap();
    root.dispatchEvent(new CustomEvent("insular:render", { bubbles: true }));
  };
  const syncFocusTrap = () => {
    if (!options.focusTrapSelector) {
      return;
    }
    const target = root.querySelector(options.focusTrapSelector);
    if (target && !trapCleanup) {
      trapCleanup = installFocusTrap(target, {
        doc,
        ...options.onEscape ? { onEscape: options.onEscape } : {}
      });
    } else if (!target && trapCleanup) {
      trapCleanup();
      trapCleanup = null;
    }
  };
  const handleSalt = (binding, event, element) => {
    const synthetic = {
      currentTarget: element,
      target: event.target ?? element,
      dataset: element.dataset ?? {},
      preventDefault: () => event.preventDefault(),
      key: event.key
    };
    dispatch({
      action: binding.action,
      event: synthetic,
      ...binding.arg !== undefined ? { arg: binding.arg } : {}
    });
  };
  const cleanupSalt = delegateSalt(root, [
    "click",
    "input",
    "change",
    "keydown",
    "submit"
  ], handleSalt);
  render();
  return {
    getState: () => state,
    render,
    destroy: () => {
      destroyed = true;
      clearPending();
      cleanupSalt();
      if (trapCleanup) {
        trapCleanup();
        trapCleanup = null;
      }
      while (root.firstChild) {
        root.removeChild(root.firstChild);
      }
      prevView = null;
    }
  };
}
function hasComponentAncestor(root) {
  const parent = root.parentElement;
  return Boolean(parent?.closest?.("[data-insular-component], [data-insular-island]"));
}
/** Auto-mount TSX components using `data-insular-props` or `data-props`. */
export function autoMountTsxIslands(components, options = {}) {
  const doc = options.doc ?? document;
  const mounted = [];
  for (const node of Array.from(doc.querySelectorAll("[data-insular-component]"))) {
    const root = node;
    const name = root.getAttribute("data-insular-component");
    if (!name || hasComponentAncestor(root)) {
      continue;
    }
    const component = components[name];
    if (!component) {
      continue;
    }
    const parsed = parseIslandProps(root.getAttribute("data-insular-props") || root.getAttribute("data-props"));
    const props = parsed.ok ? parsed.value : {};
    mounted.push(mountTsxComponent(component, root, props, options));
  }
  return {
    mounted,
    destroy: () => {
      for (const mount of mounted) {
        mount.destroy();
      }
    }
  };
}
