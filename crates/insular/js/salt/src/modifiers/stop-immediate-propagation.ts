/**
 * Salt modifier: call `event.stopImmediatePropagation()`.
 *
 * @module
 */

/**
 * Stop this event and prevent other listeners on the same element from
 * receiving it.
 */
export function stopImmediatePropagation(event: Event): void {
  event.stopImmediatePropagation();
}
