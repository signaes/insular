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
export function moveItem<T>(
  items: readonly T[],
  from: number,
  to: number,
): T[] {
  if (
    from === to ||
    from < 0 ||
    to < 0 ||
    from >= items.length ||
    to >= items.length
  ) {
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
export function dragReorderIndexes(
  startIndex: number | null,
  dropIndex: number | null,
): { readonly from: number; readonly to: number } | null {
  if (
    startIndex == null ||
    dropIndex == null ||
    startIndex === dropIndex ||
    startIndex < 0 ||
    dropIndex < 0
  ) {
    return null;
  }

  return { from: startIndex, to: dropIndex };
}

/** Options for {@link installDragReorder}. */
export interface DragReorderOptions {
  readonly itemSelector: string;
  readonly handleSelector?: string;
  readonly onReorder: (from: number, to: number) => void;
}

/**
 * Install delegated HTML5 drag reorder listeners on a container.
 *
 * @returns Cleanup function detaching every listener.
 */
export function installDragReorder(
  container: Element,
  options: DragReorderOptions,
): () => void {
  let startIndex: number | null = null;
  const items = () =>
    Array.from(container.querySelectorAll(options.itemSelector));
  const itemFrom = (target: EventTarget | null): Element | null => {
    const element = target as Element | null;

    return element?.closest?.(options.itemSelector) ?? null;
  };

  const onDragStart = (event: Event) => {
    const target = event.target as Element | null;
    const origin = options.handleSelector
      ? (target?.closest?.(options.handleSelector) ?? null)
      : target;
    const item = origin?.closest?.(options.itemSelector) ?? null;
    startIndex = item ? items().indexOf(item) : -1;

    if (startIndex < 0) {
      startIndex = null;
    }
  };
  const onDragOver = (event: Event) => {
    event.preventDefault?.();
  };
  const onDrop = (event: Event) => {
    const item = itemFrom(event.target);
    const dropIndex = item ? items().indexOf(item) : -1;
    const pair = dragReorderIndexes(
      startIndex,
      dropIndex >= 0 ? dropIndex : null,
    );

    startIndex = null;

    if (pair) {
      options.onReorder(pair.from, pair.to);
    }
  };
  const onDragEnd = () => {
    startIndex = null;
  };

  container.addEventListener("dragstart", onDragStart);
  container.addEventListener("dragover", onDragOver);
  container.addEventListener("drop", onDrop);
  container.addEventListener("dragend", onDragEnd);

  return () => {
    container.removeEventListener("dragstart", onDragStart);
    container.removeEventListener("dragover", onDragOver);
    container.removeEventListener("drop", onDrop);
    container.removeEventListener("dragend", onDragEnd);
  };
}
