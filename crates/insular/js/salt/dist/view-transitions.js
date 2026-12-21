/** View transitions for bridge swaps. @module */
/** Run update in a view transition. */
export function withViewTransition(update) {
  const doc = document;
  if (typeof doc.startViewTransition === "function") doc.startViewTransition(update);
  else update();
}
