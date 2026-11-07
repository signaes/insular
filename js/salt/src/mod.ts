/**
 * Insular salt — lightweight client-only interactivity.
 *
 * @module
 */

export * from "./core.ts";
export { matches } from "./filters/keyboard.ts";
export { toggle } from "./actions/toggle.ts";
export { show } from "./actions/show.ts";
export { hide } from "./actions/hide.ts";
export { addClass } from "./actions/add-class.ts";
export { removeClass } from "./actions/remove-class.ts";
export { send } from "./actions/send.ts";
export { get } from "./actions/get.ts";
export { post } from "./actions/post.ts";
export { request } from "./actions/request.ts";
export { getComponent } from "./actions/get-component.ts";
export { postComponent } from "./actions/post-component.ts";
export { putComponent } from "./actions/put-component.ts";
export { bridgeRequest } from "./bridge.ts";
export { mountBridgeLinks } from "./bridge-links.ts";
export { mountBridgeStreams } from "./bridge-stream.ts";
export { preventDefault } from "./modifiers/prevent-default.ts";
export { stopPropagation } from "./modifiers/stop-propagation.ts";
export { stopImmediatePropagation } from "./modifiers/stop-immediate-propagation.ts";

import { type Registry, type Scope, mount } from "./core.ts";
import { matches } from "./filters/keyboard.ts";
import { toggle } from "./actions/toggle.ts";
import { show } from "./actions/show.ts";
import { hide } from "./actions/hide.ts";
import { addClass } from "./actions/add-class.ts";
import { removeClass } from "./actions/remove-class.ts";
import { send } from "./actions/send.ts";
import { get } from "./actions/get.ts";
import { post } from "./actions/post.ts";
import { request } from "./actions/request.ts";
import { getComponent } from "./actions/get-component.ts";
import { postComponent } from "./actions/post-component.ts";
import { putComponent } from "./actions/put-component.ts";
import { preventDefault } from "./modifiers/prevent-default.ts";
import { stopPropagation } from "./modifiers/stop-propagation.ts";
import { stopImmediatePropagation } from "./modifiers/stop-immediate-propagation.ts";

/**
 * A registry containing every built-in salt action and modifier.
 *
 * Page bundles should import only the features they need so unused actions can
 * be tree-shaken; this registry is convenient for tests and manual use.
 */
export const registry: Registry = {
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
    "put-component": putComponent,
  },
  modifiers: {
    "prevent-default": preventDefault,
    "stop-propagation": stopPropagation,
    "stop-immediate-propagation": stopImmediatePropagation,
  },
  matches,
};

/**
 * Mount salt using the full built-in registry.
 *
 * Equivalent to `mount(scope, registry)`.
 */
export function mountAll(scope: Scope = document): void {
  mount(scope, registry);
}
