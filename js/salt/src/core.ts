/**
 * Salt core: scan a DOM scope for `data-insular-salt-*` bindings and attach
 * event listeners.
 *
 * @module
 */

import { matches } from "./filters/keyboard.ts";

/**
 * A salt action receives the original DOM event and the positional arguments
 * from the binding.
 */
export type Action = (event: Event, args: unknown[]) => void;

/**
 * A salt modifier receives the original DOM event and applies a side effect
 * such as `preventDefault()`.
 */
export type Modifier = (event: Event) => void;

/**
 * Registry of actions, modifiers, and the keyboard filter matcher used by
 * {@link mount}.
 */
export interface Registry {
  /** Map from action name to implementation. */
  actions: Record<string, Action>;

  /** Map from modifier name to implementation. */
  modifiers: Record<string, Modifier>;

  /** Filter matcher used for `[filter]` expressions. */
  matches: typeof matches;
}

interface Binding {
  /** DOM event name, taken from the attribute suffix. */
  event: string;

  /** Modifier names from `@event.modifier1.modifier2`. */
  modifiers: string[];

  /** Filter values from `@event[filter1, filter2]`. */
  filters: string[];

  /** Action name and positional arguments; may be empty for modifiers-only bindings. */
  action: unknown[];
}

/** Scope that salt can scan for bindings. */
export type Scope = {
  querySelectorAll(selector: string): Iterable<Element>;
};

const HANDLERS = new WeakMap<Element, Map<string, EventListener>>();

function parseBinding(value: string): Omit<Binding, "event"> {
  const parsed = JSON.parse(value) as {
    m: string[];
    f: string[];
    a: unknown[];
  };

  return {
    modifiers: parsed.m,
    filters: parsed.f,
    action: parsed.a,
  };
}

function getAttributeNames(el: Element): string[] {
  if (typeof el.getAttributeNames === "function") {
    return el.getAttributeNames();
  }

  const names: string[] = [];

  for (let i = 0; i < el.attributes.length; i += 1) {
    names.push(el.attributes[i].name);
  }

  return names;
}

function makeHandler(
  binding: Binding,
  registry: Registry,
): EventListener {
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
    const name = first as string | undefined;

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
export function mount(scope: Scope = document, registry: Registry): void {
  for (const el of scope.querySelectorAll("*")) {
    const old = HANDLERS.get(el);

    if (old) {
      for (const [event, handler] of old) {
        el.removeEventListener(event, handler);
      }
    }

    const handlers = new Map<string, EventListener>();
    const prefix = "data-insular-salt-";

    for (const name of getAttributeNames(el)) {
      if (!name.startsWith(prefix)) {
        continue;
      }

      const event = name.slice(prefix.length);
      const binding: Binding = {
        event,
        ...parseBinding(el.getAttribute(name) ?? "{}"),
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
