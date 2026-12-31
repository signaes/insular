/**
 * Pointer and focus gesture bindings for the motion runtime.
 *
 * @module
 */

export type GestureSetter = (name: string, active: boolean) => void;

export function bindMotionGestures(
  el: Element,
  config: Record<string, unknown>,
  setGesture: GestureSetter,
): void {
  if ("whileHover" in config) {
    el.addEventListener("pointerenter", () => setGesture("hover", true));
    el.addEventListener("pointerleave", () => {
      setGesture("hover", false);
      setGesture("tap", false);
    });
  }

  if ("whileTap" in config) {
    el.addEventListener("pointerdown", () => setGesture("tap", true));
    el.addEventListener("pointerup", () => setGesture("tap", false));
    el.addEventListener("pointercancel", () => setGesture("tap", false));
  }

  if ("whileFocus" in config) {
    el.addEventListener("focus", () => setGesture("focus", true));
    el.addEventListener("blur", () => setGesture("focus", false));
  }
}
