/** Parse a salt binding attribute value JSON object. */
export function parseSaltBinding(raw) {
  if (!raw) {
    return null;
  }
  let parsed;
  try {
    parsed = JSON.parse(raw);
  } catch {
    return null;
  }
  if (typeof parsed !== "object" || parsed === null || !Array.isArray(parsed.a)) {
    return null;
  }
  const parts = parsed.a;
  if (typeof parts[0] !== "string") {
    return null;
  }
  const binding = { action: parts[0] };
  return parts.length > 1 ? {
    ...binding,
    arg: parts[1]
  } : binding;
}
/** Parse a bridge link attribute value JSON object. */
export function parseBridgeAttribute(raw) {
  if (!raw) {
    return null;
  }
  let parsed;
  try {
    parsed = JSON.parse(raw);
  } catch {
    return null;
  }
  if (typeof parsed !== "object" || parsed === null) {
    return null;
  }
  const record = parsed;
  const { target, swap, history, url } = record;
  if (typeof target !== "string" || typeof swap !== "string" || typeof history !== "string") {
    return null;
  }
  return typeof url === "string" ? {
    target,
    swap,
    history,
    url
  } : {
    target,
    swap,
    history
  };
}
/**
* Delegate salt events on an island root and dispatch parsed bindings.
*
* @returns Cleanup function detaching every listener.
*/
export function delegateSalt(root, events, handler) {
  const cleanups = [];
  for (const name of events) {
    const attribute = `data-insular-salt-${name}`;
    const listener = (event) => {
      const origin = event.target;
      const target = origin?.closest?.(`[${attribute}]`);
      if (!target) {
        return;
      }
      const binding = parseSaltBinding(target.getAttribute(attribute));
      if (binding) {
        handler(binding, event, target);
      }
    };
    root.addEventListener(name, listener);
    cleanups.push(() => root.removeEventListener(name, listener));
  }
  return () => {
    for (const cleanup of cleanups) {
      cleanup();
    }
  };
}
