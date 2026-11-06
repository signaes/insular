/**
 * Salt scope targets — resolve a target relative to the triggering element.
 *
 * @module
 */

/**
 * A scope target encoded by the build from `scope(kind, selector?)` arguments.
 */
export interface ScopeTarget {
  /** Discriminator used by {@link resolveTargets}. */
  _salt_scope: {
    /** Scope kind. */
    kind: string;

    /** Optional selector to filter scoped elements. */
    selector?: string;
  };
}

/**
 * Return `true` when `value` is a scope target object.
 */
export function isScopeTarget(value: unknown): value is ScopeTarget {
  return (
    typeof value === "object" &&
    value !== null &&
    "_salt_scope" in value &&
    typeof (value as ScopeTarget)._salt_scope.kind === "string"
  );
}
