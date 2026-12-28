/**
* Insular salt — lightweight client-only interactivity.
*
* @module
*/
import { mount } from "./core.js";
import { matches } from "./filters/keyboard.js";
import { toggle } from "./actions/toggle.js";
import { toggleExclusive } from "./actions/toggle-exclusive.js";
import { show } from "./actions/show.js";
import { hide } from "./actions/hide.js";
import { addClass } from "./actions/add-class.js";
import { removeClass } from "./actions/remove-class.js";
import { setAttr } from "./actions/set-attr.js";
import { setUrl } from "./actions/set-url.js";
import { send } from "./actions/send.js";
import { get } from "./actions/get.js";
import { post } from "./actions/post.js";
import { request } from "./actions/request.js";
import { getComponent } from "./actions/get-component.js";
import { postComponent } from "./actions/post-component.js";
import { putComponent } from "./actions/put-component.js";
import { bridgeRequest } from "./bridge.js";
import { mountBridgeLinks } from "./bridge-links.js";
import { mountBridgeStreams } from "./bridge-stream.js";
import { preventDefault } from "./modifiers/prevent-default.js";
import { stopPropagation } from "./modifiers/stop-propagation.js";
import { stopImmediatePropagation } from "./modifiers/stop-immediate-propagation.js";
export * from "./core.js";
export { matches, toggle, toggleExclusive, show, hide, addClass, removeClass, setAttr, setUrl, send, get, post, request, getComponent, postComponent, putComponent, bridgeRequest, mountBridgeLinks, mountBridgeStreams, preventDefault, stopPropagation, stopImmediatePropagation };
/**
* A registry containing every built-in salt action and modifier.
*
* Page bundles should import only the features they need so unused actions can
* be tree-shaken; this registry is convenient for tests and manual use.
*/
export const registry = {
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
