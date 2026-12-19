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
  if (!event.type.startsWith("key")) {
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
function fail(error) {
  return {
    ok: false,
    error
  };
}
function isObject(value) {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}
function parseObject(raw) {
  try {
    const value = JSON.parse(raw);
    return isObject(value) ? {
      ok: true,
      value
    } : fail("not an object");
  } catch (error) {
    return fail(String(error));
  }
}
function parseFields(raw, spec) {
  const parsed = parseObject(raw);
  if (!parsed.ok) return parsed;
  const errors = [];
  const fields = {};
  for (const [key, required] of Object.entries(spec)) {
    const value = parsed.value[key];
    if (typeof value === "string") fields[key] = value;
    else if (required || value !== undefined) errors.push(`invalid ${key}`);
  }
  if (errors.length > 0) return fail(errors.join("; "));
  return {
    ok: true,
    value: {
      fields,
      object: parsed.value
    }
  };
}
const HANDLERS = new WeakMap();
function stringArray(value, key, errors) {
  if (Array.isArray(value) && value.every((item) => typeof item === "string")) {
    return value;
  }
  errors.push(`invalid ${key}`);
  return undefined;
}
function parseBinding(value) {
  const parsed = parseObject(value);
  if (!parsed.ok) return parsed;
  const object = parsed.value;
  const errors = [];
  const m = stringArray(object.m, "m", errors);
  const f = stringArray(object.f, "f", errors);
  const a = Array.isArray(object.a) ? object.a : (errors.push("invalid a"), undefined);
  if (!m || !f || !a) return fail(errors.join("; "));
  return {
    ok: true,
    value: {
      modifiers: m,
      filters: f,
      action: a
    }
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
    if (typeof first !== "string" || first.length === 0) {
      return;
    }
    const action = registry.actions[first];
    if (action) {
      action(event, args);
    }
  };
}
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
      const parsed = parseBinding(el.getAttribute(name) ?? "{}");
      if (!parsed.ok) {
        console.error(`insular: salt binding "${name}": ${parsed.error}`);
        continue;
      }
      const binding = {
        event,
        ...parsed.value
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
function isRecord(value) {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}
function isScopeTarget(value) {
  if (!isRecord(value) || !isRecord(value._salt_scope)) {
    return false;
  }
  return typeof value._salt_scope.kind === "string";
}
function queryTargets(selector) {
  const selectors = Array.isArray(selector) ? selector : [selector];
  const seen = new Set();
  const result = [];
  for (const s of selectors) {
    if (typeof s !== "string") continue;
    try {
      for (const el of document.querySelectorAll(s)) {
        if (!seen.has(el)) {
          seen.add(el);
          result.push(el);
        }
      }
    } catch {}
  }
  return result;
}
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
  const registry = Object.getOwnPropertyDescriptor(globalThis, "__insularScopeRegistry")?.value;
  if (!isRecord(registry) || !event) {
    return [];
  }
  const resolver = registry[target._salt_scope.kind];
  if (typeof resolver !== "function") {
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

