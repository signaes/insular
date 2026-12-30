/**
* Runtime for TSX-authored island components: mount, dispatch salt actions to
* transitions, emit bridge commands, preserve focus through patches and report
* hydration mismatches.
*
* @module
*/
import { create, patch } from "./diffpatch.js";
import { delegateSalt } from "./events.js";
import { installFocusTrap } from "./focus.js";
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
  const node = create(vnode, doc);
  if (!node) {
    return "";
  }
  const element = node;
  return typeof element.outerHTML === "string" ? element.outerHTML : node.textContent ?? "";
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
  let state = component.state?.initial;
  let prevView = null;
  let trapCleanup = null;
  const render = () => {
    const view = component.render({
      props,
      state
    });
    if (options.hydrate && prevView === null) {
      const mismatch = hydrationMismatch(root.innerHTML ?? "", nodeHtml(view, doc));
      if (mismatch) {
        root.dispatchEvent(new CustomEvent("insular:hydration-mismatch", {
          bubbles: true,
          detail: mismatch
        }));
      }
    }
    const node = root.firstChild;
    if (node) {
      patch(node, view, prevView, doc);
    } else {
      const created = create(view, doc);
      if (created) {
        root.appendChild(created);
      }
    }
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
    const transition = component.transitions[binding.action];
    if (!transition) {
      return;
    }
    const synthetic = {
      currentTarget: element,
      target: event.target ?? element,
      dataset: element.dataset ?? {},
      preventDefault: () => event.preventDefault(),
      key: event.key
    };
    const result = transition({
      state,
      props,
      event: synthetic,
      ...binding.arg !== undefined ? { arg: binding.arg } : {}
    });
    if (result && typeof result === "object" && "bridge" in result) {
      const command = result.bridge;
      if (options.onBridge) {
        options.onBridge(command, event);
      } else {
        root.dispatchEvent(new CustomEvent("insular:bridge", {
          bubbles: true,
          detail: command
        }));
      }
      return;
    }
    state = result;
    render();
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
/**
* Auto-mount compiled TSX components on elements carrying
* `data-insular-component="<name>"` and optional JSON `data-props`.
*/
export function autoMountTsxIslands(components, options = {}) {
  const doc = options.doc ?? document;
  const mounted = [];
  for (const node of Array.from(doc.querySelectorAll("[data-insular-component]"))) {
    const root = node;
    const name = root.getAttribute("data-insular-component");
    if (!name) {
      continue;
    }
    const component = components[name];
    if (!component) {
      continue;
    }
    const rawProps = root.getAttribute("data-props");
    let props = {};
    if (rawProps) {
      try {
        props = JSON.parse(rawProps);
      } catch {
        props = {};
      }
    }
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
