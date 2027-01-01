/**
 * A minimal DOM mock used to run island runtime tests without a browser.
 *
 * It is intentionally not a complete DOM implementation; it only supports the
 * operations exercised by the runtime and its tests.
 *
 * @module
 */

export const ELEMENT_NODE = 1;
export const TEXT_NODE = 3;
export const DOCUMENT_FRAGMENT_NODE = 11;

/** Minimal event implementation for the mock. */
export class MockEvent {
  readonly AT_TARGET = 2;
  readonly BUBBLING_PHASE = 3;
  readonly CAPTURING_PHASE = 1;
  readonly NONE = 0;

  readonly type: string;
  readonly bubbles: boolean;
  readonly cancelable: boolean;
  readonly composed = false;
  readonly timeStamp = 0;
  readonly isTrusted = false;
  readonly eventPhase = 0;

  target: EventTarget | null = null;
  currentTarget: EventTarget | null = null;
  srcElement: EventTarget | null = null;

  returnValue: any = true;
  cancelBubble: any = false;
  defaultPrevented = false;
  private _stopped = false;
  private _stoppedImmediate = false;

  constructor(type: string, init: CustomEventInit = {}) {
    this.type = type;
    this.bubbles = init.bubbles ?? false;
    this.cancelable = init.cancelable ?? false;
  }

  composedPath(): EventTarget[] {
    return [];
  }

  initEvent(): void {}

  preventDefault(): void {
    this.defaultPrevented = true;
  }

  stopImmediatePropagation(): void {
    this._stoppedImmediate = true;
  }

  stopPropagation(): void {
    this._stopped = true;
  }

  get stopped(): boolean {
    return this._stopped;
  }

  get stoppedImmediate(): boolean {
    return this._stoppedImmediate;
  }
}

/** Minimal custom event implementation for the mock. */
export class MockCustomEvent extends MockEvent {
  readonly detail: unknown;

  get [Symbol.toStringTag](): string {
    return "CustomEvent";
  }

  constructor(type: string, init: CustomEventInit = {}) {
    super(type, init);
    this.detail = init.detail;
  }
}

/** Base class for mock DOM nodes. */
export abstract class MockNode {
  abstract readonly nodeType: number;
  abstract readonly nodeName: string;

  parentNode: MockNode | null = null;
  parentElement: MockElement | null = null;
  childNodes: MockNode[] = [];
  firstChild: MockNode | null = null;
  lastChild: MockNode | null = null;
  nextSibling: MockNode | null = null;
  previousSibling: MockNode | null = null;
  ownerDocument: MockDocument | null = null;

  abstract get textContent(): string;
  abstract set textContent(value: string);

  abstract cloneNode(deep?: boolean): MockNode;

  appendChild<T extends MockNode>(child: T): T {
    if (child instanceof MockDocumentFragment) {
      while (child.firstChild) {
        this.appendChild(child.firstChild);
      }

      return child;
    }

    if (child.parentNode) {
      child.parentNode.removeChild(child);
    }

    child.parentNode = this;
    if (this instanceof MockElement && child instanceof MockElement) {
      child.parentElement = this;
    }
    child.nextSibling = null;

    if (this.childNodes.length > 0) {
      const last = this.childNodes[this.childNodes.length - 1];
      last.nextSibling = child;
      child.previousSibling = last;
    }

    this.childNodes.push(child);
    this.firstChild = this.childNodes[0];
    this.lastChild = child;

    return child;
  }

  removeChild<T extends MockNode>(child: T): T {
    const index = this.childNodes.indexOf(child);

    if (index >= 0) {
      const prev = child.previousSibling;
      const next = child.nextSibling;

      if (prev) {
        prev.nextSibling = next;
      }

      if (next) {
        next.previousSibling = prev;
      }

      this.childNodes.splice(index, 1);
      child.parentNode = null;
      child.parentElement = null;
      child.previousSibling = null;
      child.nextSibling = null;
      this.firstChild = this.childNodes[0] ?? null;
      this.lastChild = this.childNodes[this.childNodes.length - 1] ?? null;
    }

    return child;
  }

  replaceChild<T extends MockNode>(newChild: T, oldChild: MockNode): T {
    if (newChild instanceof MockDocumentFragment) {
      while (newChild.firstChild) {
        this.insertBefore(newChild.firstChild, oldChild);
      }

      this.removeChild(oldChild);

      return newChild;
    }

    const index = this.childNodes.indexOf(oldChild);

    if (index < 0) {
      throw new Error("Node not found");
    }

    if (newChild.parentNode) {
      newChild.parentNode.removeChild(newChild);
    }

    newChild.parentNode = this;
    newChild.previousSibling = oldChild.previousSibling;
    newChild.nextSibling = oldChild.nextSibling;

    if (newChild.previousSibling) {
      newChild.previousSibling.nextSibling = newChild;
    }

    if (newChild.nextSibling) {
      newChild.nextSibling.previousSibling = newChild;
    }

    this.childNodes[index] = newChild;
    oldChild.parentNode = null;
    oldChild.previousSibling = null;
    oldChild.nextSibling = null;
    this.firstChild = this.childNodes[0] ?? null;
    this.lastChild = this.childNodes[this.childNodes.length - 1] ?? null;

    return newChild;
  }

  insertBefore<T extends MockNode>(newChild: T, refChild: MockNode | null): T {
    if (refChild == null) {
      return this.appendChild(newChild);
    }

    if (newChild instanceof MockDocumentFragment) {
      while (newChild.firstChild) {
        this.insertBefore(newChild.firstChild, refChild);
      }

      return newChild;
    }

    const index = this.childNodes.indexOf(refChild);

    if (index < 0) {
      throw new Error("Reference node not found");
    }

    if (newChild.parentNode) {
      newChild.parentNode.removeChild(newChild);
    }

    newChild.parentNode = this;
    newChild.nextSibling = refChild;
    newChild.previousSibling = refChild.previousSibling;

    if (refChild.previousSibling) {
      refChild.previousSibling.nextSibling = newChild;
    }

    refChild.previousSibling = newChild;
    this.childNodes.splice(index, 0, newChild);
    this.firstChild = this.childNodes[0] ?? null;
    this.lastChild = this.childNodes[this.childNodes.length - 1] ?? null;

    return newChild;
  }

  remove(): void {
    if (this.parentNode) {
      this.parentNode.removeChild(this);
    }
  }

  hasChildNodes(): boolean {
    return this.childNodes.length > 0;
  }

  contains(node: MockNode | null): boolean {
    if (node == null) {
      return false;
    }

    let current: MockNode | null = node;

    while (current) {
      if (current === this) {
        return true;
      }

      current = current.parentNode;
    }

    return false;
  }
}

/** Mock text node. */
export class MockTextNode extends MockNode {
  readonly nodeType = TEXT_NODE;
  readonly nodeName = "#text";

  private _data: string;

  constructor(data: string) {
    super();
    this._data = String(data);
  }

  get data(): string {
    return this._data;
  }

  set data(value: string) {
    this._data = String(value);
  }

  get textContent(): string {
    return this._data;
  }

  set textContent(value: string) {
    this._data = String(value);
  }

  get length(): number {
    return this._data.length;
  }

  cloneNode(): MockTextNode {
    return new MockTextNode(this._data);
  }
}

/** Mock document fragment. */
export class MockDocumentFragment extends MockNode {
  readonly nodeType = DOCUMENT_FRAGMENT_NODE;
  readonly nodeName = "#document-fragment";

  get textContent(): string {
    return this.childNodes.map((child) => child.textContent).join("");
  }

  set textContent(value: string) {
    this.childNodes.length = 0;
    this.firstChild = null;
    this.lastChild = null;
    this.appendChild(new MockTextNode(value));
  }

  cloneNode(deep = false): MockDocumentFragment {
    const copy = new MockDocumentFragment();

    if (deep) {
      for (const child of this.childNodes) {
        copy.appendChild(child.cloneNode(true));
      }
    }

    return copy;
  }
}

/** Mock element node. */
export class MockElement extends MockNode {
  readonly nodeType = ELEMENT_NODE;
  readonly nodeName: string;
  readonly tagName: string;

  namespaceURI: string | null = null;
  private _attributes = new Map<string, string>();
  private _listeners = new Map<
    string,
    Array<{
      readonly listener: EventListenerOrEventListenerObject;
      readonly capture: boolean;
    }>
  >();
  selectionStart: number | null = null;
  selectionEnd: number | null = null;

  constructor(tag: string) {
    super();
    this.nodeName = tag.toUpperCase();
    this.tagName = tag.toUpperCase();
  }

  focus(): void {
    if (this.ownerDocument) {
      this.ownerDocument.activeElement = this;
    }
  }

  setSelectionRange(start: number, end: number): void {
    this.selectionStart = start;
    this.selectionEnd = end;
  }

  get textContent(): string {
    return this.childNodes.map((child) => child.textContent).join("");
  }

  set textContent(value: string) {
    this.childNodes.length = 0;
    this.firstChild = null;
    this.lastChild = null;
    this.appendChild(new MockTextNode(value));
  }

  get innerHTML(): string {
    return this.childNodes
      .map((child) =>
        child instanceof MockElement ? child.outerHTML : child.textContent,
      )
      .join("");
  }

  set innerHTML(html: string) {
    this.childNodes.length = 0;
    this.firstChild = null;
    this.lastChild = null;
    this.appendChild(new MockRawContainer(html));
  }

  get outerHTML(): string {
    const attrs = Array.from(this._attributes.entries())
      .map(([name, value]) => ` ${name}="${escapeHtml(String(value))}"`)
      .join("");

    const tag = this.tagName.toLowerCase();

    if (this.childNodes.length === 0) {
      return `<${tag}${attrs}></${tag}>`;
    }

    return `<${tag}${attrs}>${this.innerHTML}</${tag}>`;
  }

  set outerHTML(html: string) {
    if (this.parentNode) {
      this.parentNode.replaceChild(new MockRawContainer(html), this);
    }
  }

  get children(): MockElement[] {
    return this.childNodes.filter(
      (child) => child instanceof MockElement,
    ) as MockElement[];
  }

  get className(): string {
    return this._attributes.get("class") ?? "";
  }

  set className(value: string) {
    this._attributes.set("class", value);
  }

  get classList(): DOMTokenList {
    const classes = (this._attributes.get("class") ?? "")
      .split(/\s+/)
      .filter(Boolean);

    return {
      length: classes.length,
      value: classes.join(" "),
      contains: (token: string) => classes.includes(token),
      add: (...tokens: string[]) => {
        for (const token of tokens) {
          if (!classes.includes(token)) {
            classes.push(token);
          }
        }
        this._attributes.set("class", classes.join(" "));
      },
      remove: (...tokens: string[]) => {
        const set = new Set(tokens);
        const next = classes.filter((c) => !set.has(c));
        this._attributes.set("class", next.join(" "));
      },
      toggle: (token: string, force?: boolean) => {
        const has = classes.includes(token);
        const add = force ?? !has;

        if (add) {
          if (!has) classes.push(token);
        } else {
          const index = classes.indexOf(token);
          if (index >= 0) classes.splice(index, 1);
        }

        this._attributes.set("class", classes.join(" "));
        return add;
      },
      replace: (oldToken: string, newToken: string) => {
        const index = classes.indexOf(oldToken);
        if (index >= 0) {
          classes[index] = newToken;
          this._attributes.set("class", classes.join(" "));
        }
      },
      forEach: (
        callback: (value: string, index: number, list: DOMTokenList) => void,
      ) => {
        classes.forEach((value, index) =>
          callback(value, index, this.classList),
        );
      },
      item: (index: number) => classes[index] ?? null,
      supports: () => false,
      entries: () => classes.entries(),
      keys: () => classes.keys(),
      values: () => classes.values(),
    } as unknown as DOMTokenList;
  }

  getAttribute(name: string): string | null {
    const value = this._attributes.get(name.toLowerCase());

    return value === undefined ? null : String(value);
  }

  setAttribute(name: string, value: string): void {
    this._attributes.set(name.toLowerCase(), String(value));
  }

  removeAttribute(name: string): void {
    this._attributes.delete(name.toLowerCase());
  }

  hasAttribute(name: string): boolean {
    return this._attributes.has(name.toLowerCase());
  }

  getAttributeNames(): string[] {
    return Array.from(this._attributes.keys());
  }

  get attributes(): NamedNodeMap {
    const items = Array.from(this._attributes.entries()).map(
      ([name, value]) => ({ name, value }),
    );
    return items as unknown as NamedNodeMap;
  }

  addEventListener(
    type: string,
    listener: EventListenerOrEventListenerObject | null,
    options?: AddEventListenerOptions | boolean,
  ): void {
    if (listener == null) {
      return;
    }

    const key = type.toLowerCase();
    const list = this._listeners.get(key) ?? [];
    const capture =
      typeof options === "boolean" ? options : options?.capture === true;

    list.push({ listener, capture });
    this._listeners.set(key, list);
  }

  removeEventListener(
    type: string,
    listener: EventListenerOrEventListenerObject | null,
    options?: EventListenerOptions | boolean,
  ): void {
    if (listener == null) {
      return;
    }

    const key = type.toLowerCase();
    const list = this._listeners.get(key) ?? [];
    const capture =
      typeof options === "boolean" ? options : options?.capture === true;
    const index = list.findIndex(
      (entry) => entry.listener === listener && entry.capture === capture,
    );

    if (index >= 0) {
      list.splice(index, 1);
    }
  }

  dispatchEvent(event: Event): boolean {
    const mockEvent = wrapEvent(event);

    mockEvent.target = this as unknown as EventTarget;

    const path: MockElement[] = [this];

    for (
      let node: MockNode | null = this.parentNode;
      node;
      node = node.parentNode
    ) {
      if (node instanceof MockElement) {
        path.push(node);
      }
    }

    for (const ancestor of path.slice(1).reverse()) {
      ancestor.invokeListeners(ancestor, mockEvent, true);

      if (mockEvent.stopped) {
        return true;
      }
    }

    this.invokeListeners(this, mockEvent, true);

    if (mockEvent.stopped) {
      return true;
    }

    const previousCurrent = mockEvent.currentTarget;
    this.invokeListeners(this, mockEvent, false);
    mockEvent.currentTarget = previousCurrent;

    if (!mockEvent.bubbles || mockEvent.stopped) {
      return true;
    }

    for (const ancestor of path.slice(1)) {
      ancestor.invokeListeners(ancestor, mockEvent, false);

      if (mockEvent.stopped) {
        break;
      }
    }

    return true;
  }

  private invokeListeners(
    target: MockElement,
    event: MockEvent,
    capture: boolean,
  ): void {
    event.currentTarget = target as unknown as EventTarget;

    const key = event.type.toLowerCase();
    const list = this._listeners.get(key) ?? [];

    for (const { listener, capture: listenerCapture } of list) {
      if (listenerCapture !== capture) {
        continue;
      }

      if (event.stoppedImmediate) {
        break;
      }

      if (typeof listener === "function") {
        listener(event as unknown as Event);
      } else {
        listener.handleEvent(event as unknown as Event);
      }
    }
  }

  querySelectorAll(selector: string): MockElement[] {
    const parts = selector.trim().split(/\s+/).filter(Boolean);

    if (parts.length === 0) {
      return [];
    }

    const all: MockElement[] = [];
    const walk = (node: MockNode) => {
      for (const child of node.childNodes) {
        if (child instanceof MockElement) {
          all.push(child);
          walk(child);
        }
      }
    };

    walk(this);

    return all.filter((element) => {
      if (!matchesSelector(element, parts[parts.length - 1])) {
        return false;
      }

      let current = element.parentElement;
      let partIndex = parts.length - 2;

      while (partIndex >= 0 && current) {
        if (current !== null && matchesSelector(current, parts[partIndex])) {
          partIndex -= 1;
        }

        current = current.parentElement;
      }

      return partIndex < 0;
    });
  }

  querySelector(selector: string): MockElement | null {
    return this.querySelectorAll(selector)[0] ?? null;
  }

  getElementsByTagName(tagName: string): MockElement[] {
    return this.querySelectorAll(tagName);
  }

  matches(selector: string): boolean {
    return matchesSelector(this, selector);
  }

  closest(selector: string): MockElement | null {
    if (matchesSelector(this, selector)) {
      return this;
    }

    let current = this.parentElement;

    while (current) {
      if (matchesSelector(current, selector)) {
        return current;
      }

      current = current.parentElement;
    }

    return null;
  }

  insertAdjacentHTML(position: string, html: string): void {
    const container = new MockRawContainer(html);

    switch (position) {
      case "beforebegin":
        this.parentNode?.insertBefore(container, this);
        break;
      case "afterbegin":
        this.insertBefore(container, this.firstChild);
        break;
      case "beforeend":
        this.appendChild(container);
        break;
      case "afterend":
        this.parentNode?.insertBefore(container, this.nextSibling);
        break;
    }
  }

  cloneNode(deep = false): MockElement {
    const copy = new MockElement(this.tagName);

    for (const [name, value] of this._attributes) {
      copy._attributes.set(name, value);
    }

    if (deep) {
      for (const child of this.childNodes) {
        copy.appendChild(child.cloneNode(true));
      }
    }

    return copy;
  }
}

class MockRawContainer extends MockNode {
  readonly nodeType = TEXT_NODE;
  readonly nodeName = "#raw";

  constructor(private _html: string) {
    super();
  }

  get textContent(): string {
    return this._html;
  }

  set textContent(value: string) {
    this._html = value;
  }

  cloneNode(): MockRawContainer {
    return new MockRawContainer(this._html);
  }
}

/** Minimal comment node for range markers. */
export class MockComment extends MockNode {
  readonly nodeType = 8;
  readonly nodeName = "#comment";

  constructor(public data: string) {
    super();
  }

  get textContent(): string {
    return this.data;
  }

  set textContent(value: string) {
    this.data = value;
  }

  cloneNode(): MockComment {
    return new MockComment(this.data);
  }
}

/** Minimal document implementation for the mock. */
export class MockDocument {
  body = new MockElement("body");
  documentElement = new MockElement("html");
  activeElement: MockElement | null = null;

  constructor() {
    this.documentElement.appendChild(this.body);
  }

  createElement(tag: string): MockElement {
    const element = new MockElement(tag);
    element.ownerDocument = this;
    return element;
  }

  createElementNS(namespace: string, tag: string): MockElement {
    const element = new MockElement(tag);
    element.ownerDocument = this;
    element.namespaceURI = namespace;
    return element;
  }

  createTextNode(data: string): MockTextNode {
    const node = new MockTextNode(data);
    node.ownerDocument = this;
    return node;
  }

  createComment(data: string): MockComment {
    const node = new MockComment(data);
    node.ownerDocument = this;
    return node;
  }

  createDocumentFragment(): MockDocumentFragment {
    const fragment = new MockDocumentFragment();
    fragment.ownerDocument = this;
    return fragment;
  }

  createEvent(type: string): MockEvent {
    return new MockEvent(type);
  }

  querySelectorAll(selector: string): MockElement[] {
    return this.body.querySelectorAll(selector);
  }

  querySelector(selector: string): MockElement | null {
    return this.body.querySelector(selector);
  }
}

function matchesSelector(element: MockElement, selector: string): boolean {
  return selector
    .split(",")
    .some((part) => matchesSimpleSelector(element, part.trim()));
}

function matchesSimpleSelector(
  element: MockElement,
  selector: string,
): boolean {
  if (selector === "*") {
    return true;
  }

  if (selector.startsWith(".")) {
    const classValue = element.getAttribute("class") ?? "";
    const classes = String(classValue).split(/\s+/).filter(Boolean);

    return classes.includes(selector.slice(1));
  }

  if (selector.startsWith("#")) {
    return element.getAttribute("id") === selector.slice(1);
  }

  if (selector.startsWith("[") && selector.endsWith("]")) {
    const inner = selector.slice(1, -1);
    const [name, value] = inner.split("=");

    if (value != null) {
      return element.getAttribute(name) === value.replace(/"/g, "");
    }

    return element.hasAttribute(name);
  }

  return element.tagName.toLowerCase() === selector.toLowerCase();
}

function escapeHtml(text: string): string {
  return text
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;");
}

function wrapEvent(event: Event): MockEvent {
  if (event instanceof MockEvent) {
    return event;
  }

  const init = {
    bubbles: event.bubbles,
    cancelable: event.cancelable,
  };

  if (Object.prototype.toString.call(event) === "[object CustomEvent]") {
    return new MockCustomEvent(event.type, {
      ...init,
      detail: (event as CustomEvent).detail,
    });
  }

  return new MockEvent(event.type, init);
}
