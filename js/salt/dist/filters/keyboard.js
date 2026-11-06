/**
* Keyboard event filter matching for salt bindings.
*
* @module
*/
const KEY_MAP = {
  esc: "Escape",
  enter: "Enter",
  space: " ",
  tab: "Tab",
  up: "ArrowUp",
  down: "ArrowDown",
  left: "ArrowLeft",
  right: "ArrowRight",
  backspace: "Backspace",
  del: "Delete"
};
const MODIFIERS = new Set([
  "ctrl",
  "alt",
  "shift",
  "meta"
]);
function matchesKey(event, filter) {
  const mapped = KEY_MAP[filter];
  if (mapped !== undefined) {
    return event.key === mapped;
  }
  return event.key.toLowerCase() === filter.toLowerCase();
}
function matchesModifier(event, filter) {
  switch (filter) {
    case "ctrl": return event.ctrlKey;
    case "alt": return event.altKey;
    case "shift": return event.shiftKey;
    case "meta": return event.metaKey;
    default: return false;
  }
}
/**
* Return `true` when every filter in `filters` matches the keyboard event.
*
* Non-keyboard events always return `false`.
*/
export function matches(event, filters) {
  if (!/^key/.test(event.type)) {
    return false;
  }
  const keyEvent = event;
  for (const filter of filters) {
    const isModifier = MODIFIERS.has(filter);
    const ok = isModifier ? matchesModifier(keyEvent, filter) : matchesKey(keyEvent, filter);
    if (!ok) {
      return false;
    }
  }
  return true;
}
