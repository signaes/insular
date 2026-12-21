/** View transitions for bridge swaps. @module */

/** Run update in a view transition. */
export function withViewTransition(update: () => void): void {
  const doc = document as Document & {
    startViewTransition?: (update: () => void) => unknown;
  };

  if (typeof doc.startViewTransition === "function")
    doc.startViewTransition(update);
  else update();
}
