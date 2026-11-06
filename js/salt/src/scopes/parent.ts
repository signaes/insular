/**
 * Salt scope: parent of the triggering element.
 *
 * @module
 */

/**
 * Resolve the parent scope.
 *
 * - Without a selector, returns the direct parent element of the trigger.
 * - With a selector, walks up the ancestors and returns the first one that
 *   matches.
 */
export function resolveParent(
  selector: string | undefined,
  event: Event,
): Element[] {
  const trigger = event.currentTarget;

  if (!(trigger instanceof Element)) {
    return [];
  }

  if (!selector) {
    return trigger.parentElement ? [trigger.parentElement] : [];
  }

  let current: Element | null = trigger.parentElement;

  while (current) {
    if (current.matches(selector)) {
      return [current];
    }
    current = current.parentElement;
  }

  return [];
}
