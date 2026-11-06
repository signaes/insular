/**
 * Salt scope: siblings of the triggering element.
 *
 * @module
 */

/**
 * Resolve the siblings scope.
 *
 * Returns the trigger's siblings (excluding the trigger itself). If `selector`
 * is provided, only matching siblings are returned.
 */
export function resolveSiblings(
  selector: string | undefined,
  event: Event,
): Element[] {
  const trigger = event.currentTarget;

  if (!(trigger instanceof Element) || !trigger.parentElement) {
    return [];
  }

  const siblings = Array.from(trigger.parentElement.children).filter(
    (child) => child !== trigger,
  );

  if (!selector) {
    return siblings;
  }

  return siblings.filter((child) => child.matches(selector));
}
