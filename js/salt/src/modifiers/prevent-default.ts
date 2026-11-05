/**
 * Salt modifier: call `event.preventDefault()`.
 *
 * @module
 */

/**
 * Prevent the default browser action for this event.
 */
export function preventDefault(event: Event): void {
  event.preventDefault();
}
