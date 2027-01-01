/** Salt core: bind salt attributes to handlers. @module */

import { matches } from "./filters/keyboard.ts";
import type { ScopeTarget } from "./scopes.ts";

/** Salt action handler. */
export type Action = (event: Event, args: unknown[]) => void;

/** Salt modifier handler. */
export type Modifier = (event: Event) => void;

/** Salt action/modifier registry. */
export interface Registry {
  actions: Record<string, Action>;

  modifiers: Record<string, Modifier>;

  matches: typeof matches;
}

export type ParseResult<T> =
  | { ok: true; value: T }
  | { ok: false; error: string };

export function fail(error: string): { ok: false; error: string } {
  return { ok: false, error };
}

export function isObject(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

export function parseObject(raw: string): ParseResult<Record<string, unknown>> {
  try {
    const value: unknown = JSON.parse(raw);
    return isObject(value) ? { ok: true, value } : fail("not an object");
  } catch (error) {
    return fail(String(error));
  }
}

export function parseFields(
  raw: string,
  spec: Record<string, boolean>,
): ParseResult<{
  fields: Record<string, string | undefined>;
  object: Record<string, unknown>;
}> {
  const parsed = parseObject(raw);
  if (!parsed.ok) return parsed;
  const errors: string[] = [];
  const fields: Record<string, string | undefined> = {};
  for (const [key, required] of Object.entries(spec)) {
    const value = parsed.value[key];
    if (typeof value === "string") fields[key] = value;
    else if (required || value !== undefined) errors.push(`invalid ${key}`);
  }
  if (errors.length > 0) return fail(errors.join("; "));
  return { ok: true, value: { fields, object: parsed.value } };
}

interface Binding {
  event: string;

  modifiers: string[];

  filters: string[];

  action: unknown[];
}

/** Scope scanned by mount. */
export type Scope = {
  querySelectorAll(selector: string): Iterable<Element>;
};

const HANDLERS = new WeakMap<Element, Map<string, EventListener>>();

export function isStringArray(value: unknown): value is string[] {
  return (
    Array.isArray(value) && value.every((item) => typeof item === "string")
  );
}

export function isScopeTarget(value: unknown): value is ScopeTarget {
  return (
    isObject(value) &&
    isObject(value._salt_scope) &&
    typeof value._salt_scope.kind === "string"
  );
}

function argKind(value: unknown): string {
  if (value === null) return "null";
  if (Array.isArray(value)) return "array";
  return typeof value;
}

export function readStringArg(
  args: unknown[],
  index: number,
  name: string,
  errors: string[],
): string | undefined {
  if (index >= args.length || args[index] === undefined) {
    errors.push(`missing ${name}`);
    return undefined;
  }

  const value = args[index];

  if (typeof value !== "string") {
    errors.push(`bad ${name}: expected a string, got ${argKind(value)}`);
    return undefined;
  }

  return value;
}

export function readNonEmptyStringArg(
  args: unknown[],
  index: number,
  name: string,
  errors: string[],
): string | undefined {
  const value = readStringArg(args, index, name, errors);

  if (value === undefined) return undefined;

  if (value.length === 0) {
    errors.push(`bad ${name}: expected a non-empty string`);
    return undefined;
  }

  return value;
}

export function readOptionalStringArg(
  args: unknown[],
  index: number,
  name: string,
  errors: string[],
): string | undefined {
  if (index >= args.length || args[index] === undefined) return undefined;

  return readStringArg(args, index, name, errors);
}

function readTargetValue(
  value: unknown,
  name: string,
  errors: string[],
): unknown {
  if (
    value === undefined ||
    typeof value === "string" ||
    isStringArray(value) ||
    isScopeTarget(value)
  ) {
    return value;
  }

  errors.push(
    `bad ${name}: target selector must be a string, an array of strings, or a scope target`,
  );
  return undefined;
}

export function readRequiredTargetArg(
  args: unknown[],
  index: number,
  name: string,
  errors: string[],
): unknown {
  if (index >= args.length) {
    errors.push(`missing ${name}`);
    return undefined;
  }

  return readTargetValue(args[index], name, errors);
}

export function readOptionalTargetArg(
  args: unknown[],
  index: number,
  name: string,
  errors: string[],
): unknown {
  if (index >= args.length) return undefined;

  return readTargetValue(args[index], name, errors);
}

export function logActionError(
  action: string,
  errors: readonly string[],
): void {
  console.error(`insular: ${action}: ${errors.join("; ")}`);
}

function stringArray(
  value: unknown,
  key: string,
  errors: string[],
): string[] | undefined {
  if (isStringArray(value)) return value;
  errors.push(`invalid ${key}`);
  return undefined;
}

function parseBinding(value: string): ParseResult<Omit<Binding, "event">> {
  const parsed = parseObject(value);
  if (!parsed.ok) return parsed;
  const object = parsed.value;
  const errors: string[] = [];
  const m = stringArray(object.m, "m", errors);
  const f = stringArray(object.f, "f", errors);
  const a = Array.isArray(object.a)
    ? object.a
    : (errors.push("invalid a"), undefined);
  if (!m || !f || !a) return fail(errors.join("; "));
  return { ok: true, value: { modifiers: m, filters: f, action: a } };
}

function getAttributeNames(el: Element): string[] {
  if (typeof el.getAttributeNames === "function") return el.getAttributeNames();

  return Array.from(el.attributes, (attribute) => attribute.name);
}

function insideIsland(el: Element): boolean {
  return (
    typeof el.closest === "function" &&
    el.closest("[data-insular-island]") !== null
  );
}

function isCompactIslandBinding(value: string): boolean {
  const parsed = parseObject(value);

  if (!parsed.ok) return false;

  return (
    !("m" in parsed.value) &&
    !("f" in parsed.value) &&
    Array.isArray(parsed.value.a)
  );
}

function makeHandler(binding: Binding, registry: Registry): EventListener {
  return (event) => {
    if (
      binding.filters.length > 0 &&
      !registry.matches(event, binding.filters)
    ) {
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
export function mount(scope: Scope = document, registry: Registry): void {
  for (const el of scope.querySelectorAll("*")) {
    const old = HANDLERS.get(el);

    if (old) {
      for (const [event, handler] of old) {
        el.removeEventListener(event, handler);
      }

      HANDLERS.delete(el);
    }

    const handlers = new Map<string, EventListener>();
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

      const binding: Binding = {
        event,
        ...parsed.value,
      };
      const handler = makeHandler(binding, registry);

      el.addEventListener(event, handler);
      handlers.set(event, handler);
    }

    if (handlers.size > 0) HANDLERS.set(el, handlers);
    else HANDLERS.delete(el);
  }
}
