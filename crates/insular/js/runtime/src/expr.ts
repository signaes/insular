/**
 * Expression helpers that mirror the insular server-side expression semantics.
 *
 * These are used by generated views so that client-side evaluation matches the
 * interpreter exactly.
 *
 * @module
 */

/**
 * Safely read a dot path from an object, returning `null` when the path is
 * missing or the intermediate value is not an object/array.
 *
 * @param obj - Object to read from.
 * @param path - Dot-separated path such as `user.name` or `items.0`.
 */
export function get(obj: unknown, path: string): unknown {
  if (obj == null) {
    return null;
  }

  const keys = path.split(".");
  let current: unknown = obj;

  for (const key of keys) {
    if (current == null) {
      return null;
    }

    if (Array.isArray(current)) {
      const index = Number(key);

      if (Number.isNaN(index)) {
        return null;
      }

      current = current[index];
      continue;
    }

    if (typeof current === "object") {
      current = (current as Record<string, unknown>)[key];
      continue;
    }

    return null;
  }

  return current === undefined ? null : current;
}

/**
 * Insular truthiness.
 *
 * `null`, `false`, `0`, `0.0`, `""`, `[]`, and `{}` are falsy. Everything else
 * is truthy.
 *
 * @param value - Value to test.
 */
export function truthy(value: unknown): boolean {
  if (value == null) {
    return false;
  }

  if (value === false) {
    return false;
  }

  if (typeof value === "string" && value.length === 0) {
    return false;
  }

  if (typeof value === "number" && value === 0) {
    return false;
  }

  if (Array.isArray(value) && value.length === 0) {
    return false;
  }

  if (isPlainObject(value) && Object.keys(value).length === 0) {
    return false;
  }

  return true;
}

/**
 * Insular coalesce: returns `right` only when `left` is exactly `null`.
 *
 * @param left - Left operand.
 * @param right - Right operand.
 */
export function coalesce(left: unknown, right: unknown): unknown {
  return left === null ? right : left;
}

/**
 * Insular logical OR: returns the first truthy operand, otherwise the second.
 *
 * @param left - Left operand.
 * @param right - Right operand.
 */
export function or(left: unknown, right: unknown): unknown {
  return truthy(left) ? left : right;
}

/**
 * Insular logical AND: returns the first falsy operand, otherwise the second.
 *
 * @param left - Left operand.
 * @param right - Right operand.
 */
export function and(left: unknown, right: unknown): unknown {
  return truthy(left) ? right : left;
}

/**
 * Insular conditional selection.
 *
 * Returns `consequent` when `condition` is truthy under Insular truthiness and
 * `alternate` otherwise.
 *
 * @param condition - Value to test.
 * @param consequent - Value when truthy.
 * @param alternate - Value when falsy.
 */
export function conditional<T>(
  condition: unknown,
  consequent: T,
  alternate: T,
): T {
  return truthy(condition) ? consequent : alternate;
}

/**
 * Insular logical NOT.
 *
 * @param value - Value to negate.
 */
export function not(value: unknown): boolean {
  return !truthy(value);
}

/**
 * Insular less-than comparison.
 *
 * Numbers compare numerically; strings compare lexicographically; everything
 * else is unordered and returns `false`.
 *
 * @param a - Left operand.
 * @param b - Right operand.
 */
export function less(a: unknown, b: unknown): boolean {
  const ordering = compare(a, b);
  return ordering !== null && ordering < 0;
}

/**
 * Insular less-than-or-equal comparison.
 *
 * @param a - Left operand.
 * @param b - Right operand.
 */
export function lessEqual(a: unknown, b: unknown): boolean {
  const ordering = compare(a, b);
  return ordering !== null && ordering <= 0;
}

/**
 * Insular greater-than comparison.
 *
 * @param a - Left operand.
 * @param b - Right operand.
 */
export function greater(a: unknown, b: unknown): boolean {
  const ordering = compare(a, b);
  return ordering !== null && ordering > 0;
}

/**
 * Insular greater-than-or-equal comparison.
 *
 * @param a - Left operand.
 * @param b - Right operand.
 */
export function greaterEqual(a: unknown, b: unknown): boolean {
  const ordering = compare(a, b);
  return ordering !== null && ordering >= 0;
}

/**
 * Coerce a value to a list for `:each` iteration.
 *
 * Arrays are returned as-is; `null` and `undefined` become empty arrays;
 * anything else becomes an empty array.
 *
 * @param value - Value to coerce.
 */
export function toList(value: unknown): unknown[] {
  if (Array.isArray(value)) {
    return value;
  }

  return [];
}

function compare(a: unknown, b: unknown): number | null {
  if (typeof a === "number" && typeof b === "number") {
    if (Number.isNaN(a) || Number.isNaN(b)) {
      return null;
    }

    return a < b ? -1 : a > b ? 1 : 0;
  }

  if (typeof a === "string" && typeof b === "string") {
    return a < b ? -1 : a > b ? 1 : 0;
  }

  return null;
}

/**
 * Insular equality.
 *
 * Same-type values compare normally. `Int` and `Float` compare numerically.
 * Different types are never equal.
 *
 * @param a - Left operand.
 * @param b - Right operand.
 */
export function equal(a: unknown, b: unknown): boolean {
  if (a == null || b == null) {
    return a === b;
  }

  if (typeof a === "number" && typeof b === "number") {
    return a === b;
  }

  if (typeof a !== typeof b) {
    return false;
  }

  if (Array.isArray(a) && Array.isArray(b)) {
    if (a.length !== b.length) {
      return false;
    }

    return a.every((item, index) => equal(item, b[index]));
  }

  if (isPlainObject(a) && isPlainObject(b)) {
    const keysA = Object.keys(a);
    const keysB = Object.keys(b);

    if (keysA.length !== keysB.length) {
      return false;
    }

    return keysA.every((key) => equal(a[key], b[key]));
  }

  return a === b;
}

function isPlainObject(value: unknown): value is Record<string, unknown> {
  return value !== null && typeof value === "object" && !Array.isArray(value);
}
