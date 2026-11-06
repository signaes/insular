/**
 * Salt scope: children of the triggering element.
 *
 * @module
 */

/**
 * Resolve the children scope.
 *
 * Returns the trigger's children. If `selector` is provided, only children
 * matching the selector are returned.
 */
export function resolveChildren(
  selector: string | undefined,
  event: Event,
): Element[] {
  const trigger = event.currentTarget;

  if (!(trigger instanceof Element)) {
    return [];
  }

  const children = Array.from(trigger.children);

  if (!selector) {
    return children;
  }

  return children.filter((child) => child.matches(selector));
}
