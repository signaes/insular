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
