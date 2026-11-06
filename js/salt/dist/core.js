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
export function mount(scope = document, registry) {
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
