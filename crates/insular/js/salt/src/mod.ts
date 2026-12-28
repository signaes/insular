/**
 * Insular salt — lightweight client-only interactivity.
 *
 * @module
 */

import { type Registry, type Scope, mount } from "./core.ts";
import { matches } from "./filters/keyboard.ts";
import { toggle } from "./actions/toggle.ts";
import { toggleExclusive } from "./actions/toggle-exclusive.ts";
import { show } from "./actions/show.ts";
import { hide } from "./actions/hide.ts";
import { addClass } from "./actions/add-class.ts";
import { removeClass } from "./actions/remove-class.ts";
import { setAttr } from "./actions/set-attr.ts";
import { setUrl } from "./actions/set-url.ts";
import { send } from "./actions/send.ts";
import { get } from "./actions/get.ts";
import { post } from "./actions/post.ts";
import { request } from "./actions/request.ts";
import { getComponent } from "./actions/get-component.ts";
import { postComponent } from "./actions/post-component.ts";
import { putComponent } from "./actions/put-component.ts";
import { bridgeRequest } from "./bridge.ts";
import { mountBridgeLinks } from "./bridge-links.ts";
import { mountBridgeStreams } from "./bridge-stream.ts";
import { preventDefault } from "./modifiers/prevent-default.ts";
import { stopPropagation } from "./modifiers/stop-propagation.ts";
import { stopImmediatePropagation } from "./modifiers/stop-immediate-propagation.ts";

export * from "./core.ts";
export {
  matches,
  toggle,
  toggleExclusive,
  show,
  hide,
  addClass,
  removeClass,
  setAttr,
  setUrl,
  send,
  get,
  post,
  request,
  getComponent,
  postComponent,
  putComponent,
  bridgeRequest,
  mountBridgeLinks,
  mountBridgeStreams,
  preventDefault,
  stopPropagation,
  stopImmediatePropagation,
};

/**
 * A registry containing every built-in salt action and modifier.
 *
 * Page bundles should import only the features they need so unused actions can
 * be tree-shaken; this registry is convenient for tests and manual use.
 */
export const registry: Registry = {
  actions: {
    toggle,
    "toggle-exclusive": toggleExclusive,
    show,
    hide,
    "add-class": addClass,
    "remove-class": removeClass,
    "set-attr": setAttr,
    "set-url": setUrl,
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
