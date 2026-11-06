/**
 * Salt scope: closest matching ancestor of the triggering element.
 *
 * @module
 */

/**
 * Resolve the closest scope.
 *
 * Walks up from the trigger (including the trigger itself) and returns the
 * first element that matches `selector`. If no selector is provided, returns
 * the trigger itself.
 */
export function resolveClosest(
  selector: string | undefined,
  event: Event,
): Element[] {
  const trigger = event.currentTarget;

  if (!(trigger instanceof Element)) {
    return [];
  }

  if (!selector) {
    return [trigger];
  }

  let current: Element | null = trigger;

  while (current) {
    if (current.matches(selector)) {
      return [current];
    }
    current = current.parentElement;
  }

  return [];
}
