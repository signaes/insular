/**
* List reordering helpers for drag-and-drop islands.
*
* @module
*/
/**
* Move an item within a list without mutating the input.
*
* @returns A new array with the moved item, or the original array when the
*   indexes are invalid or equal.
*/
export function moveItem(items, from, to) {
  if (from === to || from < 0 || to < 0 || from >= items.length || to >= items.length) {
    return [...items];
  }
  const next = [...items];
  const [moved] = next.splice(from, 1);
  if (moved !== undefined) {
    next.splice(to, 0, moved);
  }
  return next;
}
/**
* Compute a reorder callback from HTML5 drag events.
*
* @returns Reorder indexes when a drag started and dropped on another index.
*/
export function dragReorderIndexes(startIndex, dropIndex) {
  if (startIndex == null || dropIndex == null || startIndex === dropIndex || startIndex < 0 || dropIndex < 0) {
    return null;
  }
  return {
    from: startIndex,
    to: dropIndex
  };
}
