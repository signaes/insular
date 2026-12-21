/**
 * Salt modifier: call `event.stopPropagation()`.
 *
 * @module
 */

/**
 * Stop this event from bubbling to ancestor elements.
 */
export function stopPropagation(event: Event): void {
  event.stopPropagation();
}
