/**
 * Resolve and deduplicate DOM targets from one or more selectors.
 *
 * @module
 */

/**
 * Query the document for every selector and return a deduplicated list of
 * matching elements in document order.
 */
export function queryTargets(selector: string | string[]): Element[] {
  const selectors = Array.isArray(selector) ? selector : [selector];
  const seen = new Set<Element>();
  const result: Element[] = [];

  for (const s of selectors) {
    for (const el of document.querySelectorAll(s)) {
      if (!seen.has(el)) {
        seen.add(el);
        result.push(el);
      }
    }
  }

  return result;
}
