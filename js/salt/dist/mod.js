/**
* Insular salt — lightweight client-only interactivity.
*
* @module
*/
export * from "./core.js";
export { matches } from "./filters/keyboard.js";
export { toggle } from "./actions/toggle.js";
export { show } from "./actions/show.js";
export { hide } from "./actions/hide.js";
export { addClass } from "./actions/add-class.js";
export { removeClass } from "./actions/remove-class.js";
export { send } from "./actions/send.js";
export { get } from "./actions/get.js";
export { post } from "./actions/post.js";
export { request } from "./actions/request.js";
export { getComponent } from "./actions/get-component.js";
export { postComponent } from "./actions/post-component.js";
export { putComponent } from "./actions/put-component.js";
export { bridgeRequest } from "./bridge.js";
export { mountBridgeLinks } from "./bridge-links.js";
export { mountBridgeStreams } from "./bridge-stream.js";
export { preventDefault } from "./modifiers/prevent-default.js";
export { stopPropagation } from "./modifiers/stop-propagation.js";
export { stopImmediatePropagation } from "./modifiers/stop-immediate-propagation.js";
import { mount } from "./core.js";
import { matches } from "./filters/keyboard.js";
import { toggle } from "./actions/toggle.js";
import { show } from "./actions/show.js";
import { hide } from "./actions/hide.js";
import { addClass } from "./actions/add-class.js";
import { removeClass } from "./actions/remove-class.js";
import { send } from "./actions/send.js";
import { get } from "./actions/get.js";
import { post } from "./actions/post.js";
import { request } from "./actions/request.js";
import { getComponent } from "./actions/get-component.js";
import { postComponent } from "./actions/post-component.js";
import { putComponent } from "./actions/put-component.js";
import { preventDefault } from "./modifiers/prevent-default.js";
import { stopPropagation } from "./modifiers/stop-propagation.js";
import { stopImmediatePropagation } from "./modifiers/stop-immediate-propagation.js";
/**
* A registry containing every built-in salt action and modifier.
*
* Page bundles should import only the features they need so unused actions can
* be tree-shaken; this registry is convenient for tests and manual use.
*/
export const registry = {
  actions: {
    toggle,
    show,
    hide,
    "add-class": addClass,
    "remove-class": removeClass,
    send,
    get,
    post,
    request,
    "get-component": getComponent,
    "post-component": postComponent,
    "put-component": putComponent
  },
  modifiers: {
    "prevent-default": preventDefault,
    "stop-propagation": stopPropagation,
    "stop-immediate-propagation": stopImmediatePropagation
  },
  matches
};
/**
* Mount salt using the full built-in registry.
*
* Equivalent to `mount(scope, registry)`.
*/
export function mountAll(scope = document) {
  mount(scope, registry);
}
