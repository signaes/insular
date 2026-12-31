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
import { parseIslandProps } from "./island.js";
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
      props: userProps,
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
