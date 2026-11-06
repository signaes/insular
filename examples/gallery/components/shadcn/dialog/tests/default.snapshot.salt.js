/**
* Keyboard event filter matching for salt bindings.
*
* @module
*/
const KEY_MAP = {
  esc: "Escape",
  enter: "Enter",
  space: " ",
  tab: "Tab",
  up: "ArrowUp",
  down: "ArrowDown",
  left: "ArrowLeft",
  right: "ArrowRight",
  backspace: "Backspace",
  del: "Delete"
};
const MODIFIERS = new Set([
  "ctrl",
  "alt",
  "shift",
  "meta"
]);
function matchesKey(event, filter) {
  const mapped = KEY_MAP[filter];
  if (mapped !== undefined) {
    return event.key === mapped;
  }
  return event.key.toLowerCase() === filter.toLowerCase();
}
function matchesModifier(event, filter) {
  switch (filter) {
    case "ctrl": return event.ctrlKey;
    case "alt": return event.altKey;
    case "shift": return event.shiftKey;
    case "meta": return event.metaKey;
    default: return false;
  }
}
/**
* Return `true` when every filter in `filters` matches the keyboard event.
*
* Non-keyboard events always return `false`.
*/
function matches(event, filters) {
  if (!/^key/.test(event.type)) {
    return false;
  }
  const keyEvent = event;
  for (const filter of filters) {
    const isModifier = MODIFIERS.has(filter);
    const ok = isModifier ? matchesModifier(keyEvent, filter) : matchesKey(keyEvent, filter);
    if (!ok) {
      return false;
    }
  }
  return true;
}
const HANDLERS = new WeakMap();
function parseBinding(value) {
  const parsed = JSON.parse(value);
  return {
    modifiers: parsed.m,
    filters: parsed.f,
    action: parsed.a
  };
}
function getAttributeNames(el) {
  if (typeof el.getAttributeNames === "function") {
    return el.getAttributeNames();
  }
  const names = [];
  for (let i = 0; i < el.attributes.length; i += 1) {
    names.push(el.attributes[i].name);
  }
  return names;
}
function makeHandler(binding, registry) {
  return (event) => {
    if (binding.filters.length > 0 && !registry.matches(event, binding.filters)) {
      return;
    }
    for (const name of binding.modifiers) {
      const modifier = registry.modifiers[name];
      if (modifier) {
        modifier(event);
      }
    }
    const [first, ...args] = binding.action;
    const name = first;
    if (!name) {
      return;
    }
    const action = registry.actions[name];
    if (action) {
      action(event, args);
    }
  };
}
/**
* Scan `scope` for `data-insular-salt-*` attributes, remove any previously
* attached salt listeners, and attach fresh listeners.
*
* This should be called once on page load and again after any island re-render
* that may have introduced new salt bindings.
*/
function mount(scope = document, registry) {
  for (const el of scope.querySelectorAll("*")) {
    const old = HANDLERS.get(el);
    if (old) {
      for (const [event, handler] of old) {
        el.removeEventListener(event, handler);
      }
    }
    const handlers = new Map();
    const prefix = "data-insular-salt-";
    for (const name of getAttributeNames(el)) {
      if (!name.startsWith(prefix)) {
        continue;
      }
      const event = name.slice(prefix.length);
      const binding = {
        event,
        ...parseBinding(el.getAttribute(name) ?? "{}")
      };
      const handler = makeHandler(binding, registry);
      el.addEventListener(event, handler);
      handlers.set(event, handler);
    }
    if (handlers.size > 0) {
      HANDLERS.set(el, handlers);
    } else {
      HANDLERS.delete(el);
    }
  }
}
/**
* Return `true` when `value` is a scope target object.
*/
function isScopeTarget(value) {
  return typeof value === "object" && value !== null && "_salt_scope" in value && typeof value._salt_scope.kind === "string";
}
/**
* Query the document for every selector and return a deduplicated list of
* matching elements in document order.
*/
function queryTargets(selector) {
  const selectors = Array.isArray(selector) ? selector : [selector];
  const seen = new Set();
  const result = [];
  for (const s of selectors) {
    for (const el of document.querySelectorAll(s)) {
      if (!seen.has(el)) {
        seen.add(el);
        result.push(el);
      }
    }
  }
  return result;
}
/**
* Resolve a salt target to a list of elements.
*
* Handles:
* - `self` or omitted → the trigger element (`event.currentTarget`).
* - `document` → `document.body`.
* - Plain selectors and arrays of selectors.
* - Scope targets encoded as `{"_salt_scope": {"kind": "...", "selector": "..."}}`.
*
* Scope resolution uses the registry populated by the generated bundle at
* `globalThis.__insularScopeRegistry`.
*/
function resolveTargets(target, event) {
  if (target === undefined || target === "self") {
    const el = event?.currentTarget;
    return el instanceof Element ? [el] : [];
  }
  if (target === "document") {
    return [document.body];
  }
  if (isScopeTarget(target)) {
    return resolveScope(target, event);
  }
  return queryTargets(target);
}
function resolveScope(target, event) {
  const registry = globalThis.__insularScopeRegistry;
  const resolver = registry?.[target._salt_scope.kind];
  if (!resolver || !event) {
    return [];
  }
  return resolver(target._salt_scope.selector, event);
}
/**
* Salt action: add a CSS class to one or more targets.
*
* @module
*/
/**
* Add `className` to every matching target.
*
* Arguments: `[target, className]`.
*/
function addClass(event, args) {
  const [target, className] = args;
  for (const el of resolveTargets(target, event)) {
    el.classList.add(className);
  }
}
/**
* Salt action: remove a CSS class from one or more targets.
*
* @module
*/
/**
* Remove `className` from every matching target.
*
* Arguments: `[target, className]`.
*/
function removeClass(event, args) {
  const [target, className] = args;
  for (const el of resolveTargets(target, event)) {
    el.classList.remove(className);
  }
}
const saltRegistry = {
  actions: {
  "add-class": addClass,
  "remove-class": removeClass
  },
  modifiers: {

  },
  matches
};
mount(document, saltRegistry);
document.addEventListener("insular:render", (event) => {
  mount(event.target, saltRegistry);
});