/**
* View transitions wrapper for bridge swaps.
*
* Uses `document.startViewTransition()` when available and falls back to a
* synchronous update when it is not.
*
* @module
*/
/**
* Run `update` inside a view transition when the browser supports it.
*/
export function withViewTransition(update) {
  const doc = document;
  if (typeof doc.startViewTransition === "function") {
    doc.startViewTransition(update);
  } else {
    update();
  }
}
