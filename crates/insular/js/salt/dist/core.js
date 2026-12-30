export function fail(error) {
  return {
    ok: false,
    error
  };
}
export function isObject(value) {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}
export function parseObject(raw) {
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
export function parseFields(raw, spec) {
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
export function isStringArray(value) {
  return Array.isArray(value) && value.every((item) => typeof item === "string");
}
function stringArray(value, key, errors) {
  if (isStringArray(value)) return value;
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
  if (typeof el.getAttributeNames === "function") return el.getAttributeNames();
  return Array.from(el.attributes, (attribute) => attribute.name);
}
function insideIsland(el) {
  return typeof el.closest === "function" && el.closest("[data-insular-island]") !== null;
}
function isCompactIslandBinding(value) {
  const parsed = parseObject(value);
  if (!parsed.ok) return false;
  return !("m" in parsed.value) && !("f" in parsed.value) && Array.isArray(parsed.value.a);
}
function makeHandler(binding, registry) {
  return (event) => {
    if (binding.filters.length > 0 && !registry.matches(event, binding.filters)) {
      return;
    }
    for (const name of binding.modifiers) {
      if (Object.hasOwn(registry.modifiers, name)) {
        registry.modifiers[name](event);
      }
    }
    const [first, ...args] = binding.action;
    if (typeof first !== "string" || first.length === 0) return;
    if (Object.hasOwn(registry.actions, first)) {
      registry.actions[first](event, args);
    }
  };
}
/** Rebind salt attributes in scope, replacing old handlers. */
export function mount(scope = document, registry) {
  for (const el of scope.querySelectorAll("*")) {
    const old = HANDLERS.get(el);
    if (old) {
      for (const [event, handler] of old) {
        el.removeEventListener(event, handler);
      }
      HANDLERS.delete(el);
    }
    const handlers = new Map();
    const prefix = "data-insular-salt-";
    for (const name of getAttributeNames(el)) {
      if (!name.startsWith(prefix)) continue;
      const event = name.slice(prefix.length);
      const raw = el.getAttribute(name) ?? "{}";
      const parsed = parseBinding(raw);
      if (!parsed.ok) {
        if (insideIsland(el) && isCompactIslandBinding(raw)) continue;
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
    if (handlers.size > 0) HANDLERS.set(el, handlers);
    else HANDLERS.delete(el);
  }
}
