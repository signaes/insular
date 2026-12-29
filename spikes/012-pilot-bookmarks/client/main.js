import { installH, renderNode } from "./h.js";
import { BookmarkManager } from "../out/bookmark-manager.js";

installH();
const root = document.querySelector("[data-bookmark-manager]");
const propsNode = document.getElementById("bookmark-props");
if (!root || !propsNode) throw new Error("bookmark manager mount point missing");
const props = JSON.parse(propsNode.textContent || "{}");
let state = structuredClone(BookmarkManager.state.initial);

function render() {
  root.innerHTML = renderNode(BookmarkManager.render({ props, state }));
}

function transitionFor(action) {
  return BookmarkManager.transitions[action];
}

function dispatch(action, target, nativeEvent) {
  const transition = transitionFor(action);
  if (!transition) return;
  const event = {
    currentTarget: target,
    target: nativeEvent ? nativeEvent.target : target,
    dataset: target instanceof HTMLElement ? target.dataset : {},
    value: target instanceof HTMLInputElement ? target.value : undefined,
  };
  const result = transition({ state, props, event });
  if (result && typeof result === "object" && "bridge" in result) return;
  state = result;
  if (action !== "editLabel" && action !== "editUrl") render();
}

root.addEventListener("click", (event) => {
  const target = event.target instanceof Element ? event.target.closest("[data-insular-salt-click]") : null;
  if (!target) return;
  const spec = JSON.parse(target.getAttribute("data-insular-salt-click") || "{}");
  const action = Array.isArray(spec.a) ? spec.a[0] : null;
  if (action) dispatch(action, target, event);
});

for (const eventName of ["input", "change"]) {
  root.addEventListener(eventName, (event) => {
    const target = event.target instanceof Element ? event.target.closest(`[data-insular-salt-${eventName}]`) : null;
    if (!target) return;
    const spec = JSON.parse(target.getAttribute(`data-insular-salt-${eventName}`) || "{}");
    const action = Array.isArray(spec.a) ? spec.a[0] : null;
    if (action) dispatch(action, target, event);
  });
}

window.__bookmarkIsland = {
  getState: () => state,
  getProps: () => props,
};
render();
