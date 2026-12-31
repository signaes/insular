/**
 * Tests for transition effect execution in both island mount paths.
 *
 * @module
 */

import { vi } from "vitest";
import { assertEquals } from "./assert.ts";
import {
  effectEvents,
  mountTsxComponent,
  transitionEvent,
  transitionOutcome,
} from "../src/component.ts";
import type { TsxComponent } from "../src/component.ts";
import {
  after,
  animationEnd,
  emitEvent,
  focusOn,
  historyPush,
  historyReplace,
  request,
  scrollIntoView,
  storageRemove,
  storageSet,
} from "../src/effects.ts";
import type { Effect } from "../src/effects.ts";
import { createIsland, type IslandModule } from "../src/island.ts";
import { fragment, h } from "../src/vdom.ts";
import type { VNode } from "../src/vdom.ts";
import { MockDocument, MockElement, MockEvent } from "./dom-mock.ts";

function asDoc(doc: MockDocument): Document {
  return doc as unknown as Document;
}

function asElement(el: MockElement): Element {
  return el as unknown as Element;
}

interface HistoryEntry {
  readonly mode: string;
  readonly url: string;
}

interface ViewMockOptions {
  readonly reduced?: boolean;
  readonly history?: HistoryEntry[];
  readonly localStorage?: Storage;
  readonly sessionStorage?: Storage;
}

function setView(doc: MockDocument, options: ViewMockOptions = {}): void {
  const history = options.history ?? [];
  const reduced = options.reduced ?? false;
  const view: Record<string, unknown> = {
    matchMedia: (query: string) => ({ matches: reduced, media: query }),
    history: {
      pushState: (_state: unknown, _title: string, url: string) => {
        history.push({ mode: "push", url });
      },
      replaceState: (_state: unknown, _title: string, url: string) => {
        history.push({ mode: "replace", url });
      },
    },
  };

  if (options.localStorage) {
    view.localStorage = options.localStorage;
  }

  if (options.sessionStorage) {
    view.sessionStorage = options.sessionStorage;
  }

  (doc as unknown as { defaultView?: unknown }).defaultView = view;
}

function withMockHtmlElement(run: () => void): void {
  const descriptor = Object.getOwnPropertyDescriptor(globalThis, "HTMLElement");
  (globalThis as unknown as Record<string, unknown>).HTMLElement = MockElement;

  try {
    run();
  } finally {
    if (descriptor === undefined) {
      delete (globalThis as unknown as Record<string, unknown>).HTMLElement;
    } else {
      Object.defineProperty(globalThis, "HTMLElement", descriptor);
    }
  }
}

function capturedErrors(run: () => void): string[] {
  const errors: string[] = [];
  const original = console.error;
  console.error = (...args: unknown[]) => {
    errors.push(args.map(String).join(" "));
  };

  try {
    run();
  } finally {
    console.error = original;
  }

  return errors;
}

function makeStorage(): {
  readonly map: Map<string, string>;
  readonly storage: Storage;
} {
  const map = new Map<string, string>();
  const storage = {
    getItem: (key: string) => map.get(key) ?? null,
    setItem: (key: string, value: string) => {
      map.set(key, value);
    },
    removeItem: (key: string) => {
      map.delete(key);
    },
  } as unknown as Storage;

  return { map, storage };
}

type PhaseModel = { readonly phase: string };
type PhaseMsg = {
  readonly action: string;
  readonly arg?: unknown;
  readonly event?: Event;
};

function moduleFrom(
  transitions: Record<
    string,
    (
      model: PhaseModel,
      arg?: unknown,
    ) => {
      readonly phase: string;
      readonly effects?: readonly Effect[];
    }
  >,
  extra: () => VNode[] = () => [],
): IslandModule<Record<string, never>, PhaseModel, PhaseMsg> {
  return {
    init: () => [{ phase: "idle" }, { tag: "none" }],
    update: (msg, model) => {
      const transition = transitions[msg.action];

      if (!transition) {
        return [model, { tag: "none" }];
      }

      const next = transition(model, msg.arg);

      return [{ phase: next.phase }, effectEvents(next.effects ?? [])];
    },
    view: (model, send) =>
      fragment(
        ...extra(),
        h("p", { class: "phase" }, model.phase),
        h(
          "button",
          {
            type: "button",
            onclick: () => send({ action: "start" }),
          },
          "go",
        ),
        ...(transitions.cancel
          ? [
              h(
                "button",
                {
                  type: "button",
                  class: "cancel",
                  onclick: () => send({ action: "cancel" }),
                },
                "cancel",
              ),
            ]
          : []),
      ),
  };
}

function click(root: MockElement, selector = "button"): void {
  const target =
    root.querySelector(selector) ?? (root.matches(selector) ? root : null);

  if (!target) {
    throw new Error(`missing ${selector}`);
  }

  target.dispatchEvent(new MockEvent("click", { bubbles: true }));
}

function phaseOf(root: MockElement): string {
  return root.querySelector(".phase")?.textContent ?? "";
}

function mount(
  module: IslandModule<Record<string, never>, PhaseModel, PhaseMsg>,
  options: ViewMockOptions = {},
): { doc: MockDocument; root: MockElement; destroy: () => void } {
  const doc = new MockDocument();
  setView(doc, options);
  const root = doc.createElement("div");
  doc.body.appendChild(root);

  return {
    doc,
    root,
    destroy: createIsland(module, asElement(root), {}, asDoc(doc)),
  };
}

test("focus effect focuses and selects a rendered element after render", () => {
  withMockHtmlElement(() => {
    const module = moduleFrom(
      {
        start: () => ({
          phase: "open",
          effects: [focusOn("#name", { select: true })],
        }),
      },
      () => [h("input", { id: "name", type: "text" })],
    );
    const { doc, root } = mount(module);
    const input = root.querySelector("#name") as unknown as MockElement & {
      value?: string;
    };
    input.value = "hello";
    click(root);

    assertEquals(phaseOf(root), "open");
    assert(doc.activeElement === input, "expected input to be focused");
    assertEquals(input.selectionStart, 0);
    assertEquals(input.selectionEnd, 5);
  });
});

test("focus effect prefers the select method when available", () => {
  withMockHtmlElement(() => {
    const module = moduleFrom(
      {
        start: () => ({
          phase: "open",
          effects: [focusOn("#name", { select: true })],
        }),
      },
      () => [h("input", { id: "name", type: "text" })],
    );
    const { root } = mount(module);
    const input = root.querySelector("#name") as unknown as MockElement & {
      select?: () => void;
    };
    let selected = 0;
    input.select = () => {
      selected += 1;
    };
    click(root);

    assertEquals(selected, 1);
    assertEquals(phaseOf(root), "open");
  });
});

test("focus effect ignores a missing selector", () => {
  withMockHtmlElement(() => {
    const module = moduleFrom({
      start: () => ({ phase: "open", effects: [focusOn("#missing")] }),
    });
    const { doc, root } = mount(module);
    click(root);

    assertEquals(doc.activeElement, null);
    assertEquals(phaseOf(root), "open");
  });
});

interface ScrollCase {
  readonly name: string;
  readonly reduced: boolean;
  readonly expectedBehavior: string;
}

test.each<ScrollCase>([
  {
    name: "scrollIntoView scrolls smoothly by default",
    reduced: false,
    expectedBehavior: "smooth",
  },
  {
    name: "scrollIntoView scrolls instantly under reduced motion",
    reduced: true,
    expectedBehavior: "auto",
  },
])("$name", ({ reduced, expectedBehavior }) => {
  const module = moduleFrom(
    {
      start: () => ({
        phase: "open",
        effects: [scrollIntoView("#panel", { block: "center" })],
      }),
    },
    () => [h("div", { id: "panel" })],
  );
  const { root } = mount(module, { reduced });
  const panel = root.querySelector("#panel") as unknown as {
    scrollIntoView: (options: { block?: string; behavior?: string }) => void;
  };
  const calls: Array<{ block?: string; behavior?: string }> = [];
  panel.scrollIntoView = (options) => {
    calls.push(options);
  };
  click(root);

  assertEquals(calls, [{ block: "center", behavior: expectedBehavior }]);
});

test("scrollIntoView ignores missing targets and non-scrollable elements", () => {
  const missing = moduleFrom({
    start: () => ({ phase: "open", effects: [scrollIntoView("#missing")] }),
  });
  const first = mount(missing);
  click(first.root);
  assertEquals(phaseOf(first.root), "open");

  const plain = moduleFrom(
    {
      start: () => ({ phase: "open", effects: [scrollIntoView(".plain")] }),
    },
    () => [h("span", { class: "plain" })],
  );
  const second = mount(plain);
  click(second.root);
  assertEquals(phaseOf(second.root), "open");
});

test("after effect dispatches a follow-up action after the delay", () => {
  vi.useFakeTimers();

  try {
    const module = moduleFrom({
      start: () => ({
        phase: "closing",
        effects: [after(100, "closed")],
      }),
      closed: (model) =>
        model.phase === "closing"
          ? { phase: "closed" }
          : { phase: model.phase },
    });
    const { root } = mount(module);
    click(root);
    assertEquals(phaseOf(root), "closing");

    vi.advanceTimersByTime(99);
    assertEquals(phaseOf(root), "closing");
    vi.advanceTimersByTime(1);
    assertEquals(phaseOf(root), "closed");
  } finally {
    vi.useRealTimers();
  }
});

test("after effect schedules its follow-up asynchronously under reduced motion", () => {
  vi.useFakeTimers();

  try {
    const module = moduleFrom({
      start: () => ({
        phase: "closing",
        effects: [after(100, "closed")],
      }),
      closed: (model) =>
        model.phase === "closing"
          ? { phase: "closed" }
          : { phase: model.phase },
    });
    const { root } = mount(module, { reduced: true });
    click(root);

    assertEquals(phaseOf(root), "closing");
    assertEquals(vi.getTimerCount(), 1);
    vi.advanceTimersByTime(1);
    assertEquals(phaseOf(root), "closed");
    assertEquals(vi.getTimerCount(), 0);
  } finally {
    vi.useRealTimers();
  }
});

test("reduced motion self-rescheduling after transition runs across timer turns and terminates", () => {
  vi.useFakeTimers();

  try {
    const module = moduleFrom({
      start: () => ({ phase: "t0", effects: [after(0, "tick")] }),
      tick: (model) => {
        if (model.phase === "t0") {
          return { phase: "t1", effects: [after(0, "tick")] };
        }

        if (model.phase === "t1") {
          return { phase: "t2", effects: [after(0, "tick")] };
        }

        return { phase: "t3" };
      },
    });
    const { root } = mount(module, { reduced: true });
    click(root);
    assertEquals(phaseOf(root), "t0");
    vi.advanceTimersByTime(10);
    assertEquals(phaseOf(root), "t3");
    assertEquals(vi.getTimerCount(), 0);
  } finally {
    vi.useRealTimers();
  }
});

test("reduced motion self-rescheduling after transition is cancelled on destroy", () => {
  vi.useFakeTimers();

  try {
    const module = moduleFrom({
      start: () => ({ phase: "loop", effects: [after(0, "tick")] }),
      tick: () => ({ phase: "loop", effects: [after(0, "tick")] }),
    });
    const { root, destroy } = mount(module, { reduced: true });
    click(root);
    assertEquals(phaseOf(root), "loop");
    assertEquals(vi.getTimerCount(), 1);
    destroy();
    assertEquals(vi.getTimerCount(), 0);
    vi.advanceTimersByTime(100);
    assertEquals(phaseOf(root), "loop");
  } finally {
    vi.useRealTimers();
  }
});

test("after effect timer is cleared on destroy and superseding transition", () => {
  vi.useFakeTimers();

  try {
    const module = moduleFrom({
      start: () => ({
        phase: "closing",
        effects: [after(100, "closed")],
      }),
      closed: (model) =>
        model.phase === "closing"
          ? { phase: "closed" }
          : { phase: model.phase },
      cancel: () => ({ phase: "cancelled" }),
    });

    const destroyed = mount(module);
    click(destroyed.root);
    assertEquals(phaseOf(destroyed.root), "closing");
    destroyed.destroy();
    assertEquals(vi.getTimerCount(), 0);
    vi.advanceTimersByTime(200);
    assertEquals(phaseOf(destroyed.root), "closing");

    const superseded = mount(module);
    click(superseded.root);
    assertEquals(vi.getTimerCount(), 1);
    click(superseded.root, ".cancel");
    assertEquals(phaseOf(superseded.root), "cancelled");
    assertEquals(vi.getTimerCount(), 0);
    vi.advanceTimersByTime(200);
    assertEquals(phaseOf(superseded.root), "cancelled");
  } finally {
    vi.useRealTimers();
  }
});

test("animationend effect updates once and ignores later events", () => {
  let renders = 0;
  const module = moduleFrom(
    {
      start: () => ({
        phase: "closing",
        effects: [animationEnd(".panel", "closed")],
      }),
      closed: (model) =>
        model.phase === "closing"
          ? { phase: "closed" }
          : { phase: model.phase },
    },
    () => [h("section", { class: "panel" })],
  );
  const { root } = mount(module);
  root.addEventListener("insular:render", () => {
    renders += 1;
  });
  click(root);
  assertEquals(phaseOf(root), "closing");
  const panel = root.querySelector(".panel") as unknown as MockElement;
  const before = renders;

  panel.dispatchEvent(new MockEvent("animationend"));
  assertEquals(phaseOf(root), "closed");
  assertEquals(renders, before + 1);
  panel.dispatchEvent(new MockEvent("animationend"));
  assertEquals(renders, before + 1);
});

test("animationend schedules its follow-up asynchronously under reduced motion and ignores missing targets", () => {
  vi.useFakeTimers();

  try {
    const reducedModule = moduleFrom(
      {
        start: () => ({
          phase: "closing",
          effects: [animationEnd(".panel", "closed")],
        }),
        closed: (model) =>
          model.phase === "closing" ? { phase: "closed" } : model,
      },
      () => [h("section", { class: "panel" })],
    );
    const reduced = mount(reducedModule, { reduced: true });
    click(reduced.root);
    assertEquals(phaseOf(reduced.root), "closing");
    assertEquals(vi.getTimerCount(), 1);
    vi.advanceTimersByTime(1);
    assertEquals(phaseOf(reduced.root), "closed");
    assertEquals(vi.getTimerCount(), 0);

    const missingModule = moduleFrom({
      start: () => ({
        phase: "closing",
        effects: [animationEnd(".missing", "closed")],
      }),
      closed: (model) =>
        model.phase === "closing" ? { phase: "closed" } : model,
    });
    const missing = mount(missingModule);
    click(missing.root);
    assertEquals(phaseOf(missing.root), "closing");
    assertEquals(vi.getTimerCount(), 0);
  } finally {
    vi.useRealTimers();
  }
});

test("animationend listener is removed on destroy and superseding transition", () => {
  const module = moduleFrom(
    {
      start: () => ({
        phase: "closing",
        effects: [animationEnd(".panel", "closed")],
      }),
      closed: (model) =>
        model.phase === "closing" ? { phase: "closed" } : model,
      cancel: () => ({ phase: "cancelled" }),
    },
    () => [h("section", { class: "panel" })],
  );

  const superseded = mount(module);
  click(superseded.root);
  click(superseded.root, ".cancel");
  const panel = superseded.root.querySelector(
    ".panel",
  ) as unknown as MockElement;
  panel.dispatchEvent(new MockEvent("animationend"));
  assertEquals(phaseOf(superseded.root), "cancelled");

  const destroyed = mount(module);
  click(destroyed.root);
  const secondPanel = destroyed.root.querySelector(
    ".panel",
  ) as unknown as MockElement;
  destroyed.destroy();
  secondPanel.dispatchEvent(new MockEvent("animationend"));
  assertEquals(phaseOf(destroyed.root), "closing");
});

test("request effect submits a form, swaps the fragment and dispatches onDone", async () => {
  const history: HistoryEntry[] = [];
  const module = moduleFrom({
    start: () => ({
      phase: "busy",
      effects: [
        request({
          url: "/save",
          method: "POST",
          form: "#edit",
          target: "#panel",
          history: "push",
          onDone: "saved",
          onError: "failed",
        }),
      ],
    }),
    saved: () => ({ phase: "saved" }),
    failed: () => ({ phase: "failed" }),
  });
  const { doc, root } = mount(module, { history });
  const panel = doc.createElement("div");
  panel.setAttribute("id", "panel");
  doc.body.appendChild(panel);
  const form = doc.createElement("form");
  form.setAttribute("id", "edit");
  const title = doc.createElement("input");
  title.setAttribute("name", "title");
  title.setAttribute("value", "Novo");
  const csrf = doc.createElement("input");
  csrf.setAttribute("name", "csrf_token");
  csrf.setAttribute("value", "tok");
  const disabled = doc.createElement("input");
  disabled.setAttribute("name", "locked");
  disabled.setAttribute("value", "no");
  disabled.setAttribute("disabled", "");
  const select = doc.createElement("select");
  select.setAttribute("name", "kind");
  select.setAttribute("value", "a");
  const note = doc.createElement("textarea");
  note.setAttribute("name", "note");
  note.textContent = "hello";
  form.appendChild(title);
  form.appendChild(csrf);
  form.appendChild(disabled);
  form.appendChild(select);
  form.appendChild(note);
  doc.body.appendChild(form);
  let capturedUrl = "";
  let capturedInit: RequestInit | undefined;
  const originalFetch = globalThis.fetch;
  globalThis.fetch = ((url: RequestInfo | URL, init?: RequestInit) => {
    capturedUrl = String(url);
    capturedInit = init;

    return Promise.resolve({
      ok: true,
      status: 200,
      text: () => Promise.resolve("<p>saved</p>"),
    } as Response);
  }) as typeof fetch;

  try {
    click(root);
    assertEquals(phaseOf(root), "busy");
    await new Promise((resolve) => setTimeout(resolve, 0));

    assertEquals(capturedUrl, "/save");
    assert(capturedInit !== undefined, "expected fetch init");
    const headers = capturedInit.headers as Record<string, string>;

    assertEquals(capturedInit.method, "POST");
    assertEquals(
      capturedInit.body,
      "title=Novo&csrf_token=tok&kind=a&note=hello",
    );
    assertEquals(headers["X-Insular-Bridge"], "1");
    assertEquals(panel.innerHTML, "<p>saved</p>");
    assertEquals(history, [{ mode: "push", url: "/save" }]);
    assertEquals(phaseOf(root), "saved");
  } finally {
    globalThis.fetch = originalFetch;
  }
});

test("request effect reads live form control values and skips non-submitting controls", async () => {
  const module = moduleFrom({
    start: () => ({
      phase: "busy",
      effects: [
        request({
          url: "/save",
          method: "POST",
          form: "#edit",
          target: "#panel",
          onDone: "saved",
        }),
      ],
    }),
    saved: () => ({ phase: "saved" }),
  });
  const { doc, root } = mount(module);
  const panel = doc.createElement("div");
  panel.setAttribute("id", "panel");
  doc.body.appendChild(panel);
  const form = doc.createElement("form");
  form.setAttribute("id", "edit");
  const typed = doc.createElement("input");
  typed.setAttribute("name", "typed");
  typed.setAttribute("value", "old");
  (typed as unknown as { value: string }).value = "new";
  const onlyProperty = doc.createElement("input");
  onlyProperty.setAttribute("name", "live");
  (onlyProperty as unknown as { value: string }).value = "live";
  const agree = doc.createElement("input");
  agree.setAttribute("name", "agree");
  agree.setAttribute("type", "checkbox");
  agree.setAttribute("value", "yes");
  (agree as unknown as { checked: boolean }).checked = true;
  const unchecked = doc.createElement("input");
  unchecked.setAttribute("name", "unchecked");
  unchecked.setAttribute("type", "checkbox");
  const defaultChecked = doc.createElement("input");
  defaultChecked.setAttribute("name", "flag");
  defaultChecked.setAttribute("type", "checkbox");
  defaultChecked.setAttribute("checked", "");
  const radioSkipped = doc.createElement("input");
  radioSkipped.setAttribute("name", "choice");
  radioSkipped.setAttribute("type", "radio");
  radioSkipped.setAttribute("value", "a");
  (radioSkipped as unknown as { checked: boolean }).checked = false;
  const radioPicked = doc.createElement("input");
  radioPicked.setAttribute("name", "choice");
  radioPicked.setAttribute("type", "radio");
  radioPicked.setAttribute("value", "b");
  (radioPicked as unknown as { checked: boolean }).checked = true;
  const skippedType = doc.createElement("input");
  skippedType.setAttribute("name", "ignored");
  skippedType.setAttribute("type", "submit");
  (skippedType as unknown as { value: string }).value = "go";
  const disabledProperty = doc.createElement("input");
  disabledProperty.setAttribute("name", "locked");
  disabledProperty.setAttribute("value", "nope");
  (disabledProperty as unknown as { disabled: boolean }).disabled = true;
  const noName = doc.createElement("input");
  noName.setAttribute("value", "nameless");
  const select = doc.createElement("select");
  select.setAttribute("name", "picked");
  (
    select as unknown as { selectedOptions: Array<{ value: string }> }
  ).selectedOptions = [{ value: "x" }];
  const selectText = doc.createElement("select");
  selectText.setAttribute("name", "text");
  (
    selectText as unknown as { selectedOptions: Array<{ textContent: string }> }
  ).selectedOptions = [{ textContent: "Plain" }];
  const selectValue = doc.createElement("select");
  selectValue.setAttribute("name", "valued");
  (selectValue as unknown as { value: string }).value = "v";
  const note = doc.createElement("textarea");
  note.setAttribute("name", "note");
  note.textContent = "old note";
  (note as unknown as { value: string }).value = "typed note";
  const rawNote = doc.createElement("textarea");
  rawNote.setAttribute("name", "raw");
  rawNote.textContent = "raw note";

  for (const child of [
    typed,
    onlyProperty,
    agree,
    unchecked,
    defaultChecked,
    radioSkipped,
    radioPicked,
    skippedType,
    disabledProperty,
    noName,
    select,
    selectText,
    selectValue,
    note,
    rawNote,
  ]) {
    form.appendChild(child);
  }

  doc.body.appendChild(form);
  let capturedBody = "";
  const originalFetch = globalThis.fetch;
  globalThis.fetch = ((_url: RequestInfo | URL, init?: RequestInit) => {
    capturedBody = String(init?.body ?? "");

    return Promise.resolve({
      ok: true,
      status: 200,
      text: () => Promise.resolve("<p>saved</p>"),
    } as Response);
  }) as typeof fetch;

  try {
    click(root);
    await new Promise((resolve) => setTimeout(resolve, 0));

    assertEquals(
      capturedBody,
      "typed=new&live=live&agree=yes&flag=on&choice=b&picked=x&text=Plain&valued=v&note=typed+note&raw=raw+note",
    );
    assertEquals(phaseOf(root), "saved");
  } finally {
    globalThis.fetch = originalFetch;
  }
});

test("request effect encodes repeated names and multi-select values in document order", async () => {
  const module = moduleFrom({
    start: () => ({
      phase: "busy",
      effects: [
        request({
          url: "/save",
          method: "POST",
          form: "#edit",
          target: "#panel",
          onDone: "saved",
        }),
      ],
    }),
    saved: () => ({ phase: "saved" }),
  });
  const { doc, root } = mount(module);
  const panel = doc.createElement("div");
  panel.setAttribute("id", "panel");
  doc.body.appendChild(panel);
  const form = doc.createElement("form");
  form.setAttribute("id", "edit");
  const firstTag = doc.createElement("input");
  firstTag.setAttribute("name", "tag");
  firstTag.setAttribute("value", "a");
  const multi = doc.createElement("select");
  multi.setAttribute("name", "lang");
  multi.setAttribute("multiple", "");
  (
    multi as unknown as { selectedOptions: Array<{ value: string }> }
  ).selectedOptions = [{ value: "en" }, { value: "es" }];
  const secondTag = doc.createElement("input");
  secondTag.setAttribute("name", "tag");
  secondTag.setAttribute("value", "b");
  const weirdDisabled = doc.createElement("input");
  weirdDisabled.setAttribute("name", "weird_disabled");
  weirdDisabled.setAttribute("value", "kept");
  (weirdDisabled as unknown as { disabled: string }).disabled = "yes";
  const checkedFalse = doc.createElement("input");
  checkedFalse.setAttribute("name", "weird_checked");
  checkedFalse.setAttribute("type", "checkbox");
  checkedFalse.setAttribute("value", "no");
  (checkedFalse as unknown as { checked: string }).checked = "yes";
  const checkedAttrFallback = doc.createElement("input");
  checkedAttrFallback.setAttribute("name", "attr_checked");
  checkedAttrFallback.setAttribute("type", "checkbox");
  checkedAttrFallback.setAttribute("value", "on");
  checkedAttrFallback.setAttribute("checked", "");
  (checkedAttrFallback as unknown as { checked: number }).checked = 1;
  const disabledByAttr = doc.createElement("input");
  disabledByAttr.setAttribute("name", "locked");
  disabledByAttr.setAttribute("value", "skip");
  disabledByAttr.setAttribute("disabled", "");
  (disabledByAttr as unknown as { disabled: boolean }).disabled = false;

  for (const child of [
    firstTag,
    multi,
    secondTag,
    weirdDisabled,
    checkedFalse,
    checkedAttrFallback,
    disabledByAttr,
  ]) {
    form.appendChild(child);
  }

  doc.body.appendChild(form);
  let capturedBody = "";
  const originalFetch = globalThis.fetch;
  globalThis.fetch = ((_url: RequestInfo | URL, init?: RequestInit) => {
    capturedBody = String(init?.body ?? "");

    return Promise.resolve({
      ok: true,
      status: 200,
      text: () => Promise.resolve("<p>saved</p>"),
    } as Response);
  }) as typeof fetch;

  try {
    click(root);
    await new Promise((resolve) => setTimeout(resolve, 0));

    assertEquals(
      capturedBody,
      "tag=a&lang=en&lang=es&tag=b&weird_disabled=kept&attr_checked=on",
    );
    assertEquals(phaseOf(root), "saved");
  } finally {
    globalThis.fetch = originalFetch;
  }
});

test("request effect reports failure through onError and bridge-error", async () => {
  const module = moduleFrom({
    start: () => ({
      phase: "busy",
      effects: [
        request({
          url: "/save",
          target: "#panel",
          onDone: "saved",
          onError: "failed",
        }),
      ],
    }),
    saved: () => ({ phase: "saved" }),
    failed: () => ({ phase: "failed" }),
  });
  const { doc, root } = mount(module);
  const panel = doc.createElement("div");
  panel.setAttribute("id", "panel");
  doc.body.appendChild(panel);
  const errors: unknown[] = [];
  panel.addEventListener("insular:bridge-error", (event) => {
    errors.push((event as CustomEvent).detail);
  });
  const originalFetch = globalThis.fetch;
  globalThis.fetch = (() =>
    Promise.resolve({
      ok: false,
      status: 500,
      text: () => Promise.resolve(""),
    } as Response)) as typeof fetch;

  try {
    click(root);
    await new Promise((resolve) => setTimeout(resolve, 0));

    assertEquals(phaseOf(root), "failed");
    assertEquals(errors.length, 1);
  } finally {
    globalThis.fetch = originalFetch;
  }
});

test("request effect sends GET form fields as a query string", async () => {
  const module = moduleFrom({
    start: () => ({
      phase: "busy",
      effects: [
        request({
          url: "/load",
          method: "GET",
          form: "#edit",
          target: "#panel",
          onDone: "saved",
        }),
      ],
    }),
    saved: () => ({ phase: "saved" }),
  });
  const { doc, root } = mount(module);
  const panel = doc.createElement("div");
  panel.setAttribute("id", "panel");
  doc.body.appendChild(panel);
  const form = doc.createElement("form");
  form.setAttribute("id", "edit");
  const query = doc.createElement("input");
  query.setAttribute("name", "q");
  query.setAttribute("value", "a b");
  form.appendChild(query);
  doc.body.appendChild(form);
  let capturedUrl = "";
  let capturedInit: RequestInit | undefined;
  const originalFetch = globalThis.fetch;
  globalThis.fetch = ((url: RequestInfo | URL, init?: RequestInit) => {
    capturedUrl = String(url);
    capturedInit = init;

    return Promise.resolve({
      ok: true,
      status: 200,
      text: () => Promise.resolve("<p>ok</p>"),
    } as Response);
  }) as typeof fetch;

  try {
    click(root);
    await new Promise((resolve) => setTimeout(resolve, 0));

    assertEquals(capturedUrl, "/load?q=a+b");
    assertEquals(capturedInit?.method, "GET");
    assertEquals(capturedInit?.body, undefined);
    assertEquals(phaseOf(root), "saved");
  } finally {
    globalThis.fetch = originalFetch;
  }
});

test("stale request follow-up is ignored by the reducer phase guard", async () => {
  const module = moduleFrom({
    start: () => ({
      phase: "closing",
      effects: [request({ url: "/save", target: "#panel", onDone: "closed" })],
    }),
    cancel: () => ({ phase: "open" }),
    closed: (model) =>
      model.phase === "closing" ? { phase: "closed" } : model,
  });
  const { doc, root } = mount(module);
  const panel = doc.createElement("div");
  panel.setAttribute("id", "panel");
  doc.body.appendChild(panel);
  let resolveFetch: (() => void) | null = null;
  const originalFetch = globalThis.fetch;
  globalThis.fetch = (() =>
    new Promise<Response>((resolve) => {
      resolveFetch = () =>
        resolve({
          ok: true,
          status: 200,
          text: () => Promise.resolve("<p>late</p>"),
        } as Response);
    })) as typeof fetch;

  try {
    click(root);
    click(root, ".cancel");
    assertEquals(phaseOf(root), "open");
    const finish = resolveFetch as (() => void) | null;

    if (!finish) {
      throw new Error("expected pending fetch");
    }

    finish();
    await new Promise((resolve) => setTimeout(resolve, 0));
    assertEquals(phaseOf(root), "open");
  } finally {
    globalThis.fetch = originalFetch;
  }
});

test("request follow-up is suppressed after unmount", async () => {
  const module = moduleFrom({
    start: () => ({
      phase: "busy",
      effects: [request({ url: "/save", target: "#panel", onDone: "saved" })],
    }),
    saved: () => ({ phase: "saved" }),
  });
  const { doc, root, destroy } = mount(module);
  const panel = doc.createElement("div");
  panel.setAttribute("id", "panel");
  doc.body.appendChild(panel);
  let resolveFetch: (() => void) | null = null;
  const originalFetch = globalThis.fetch;
  globalThis.fetch = (() =>
    new Promise<Response>((resolve) => {
      resolveFetch = () =>
        resolve({
          ok: true,
          status: 200,
          text: () => Promise.resolve("<p>done</p>"),
        } as Response);
    })) as typeof fetch;

  try {
    click(root);
    destroy();
    const finish = resolveFetch as (() => void) | null;

    if (!finish) {
      throw new Error("expected pending fetch");
    }

    finish();
    await new Promise((resolve) => setTimeout(resolve, 0));
    assertEquals(phaseOf(root), "busy");
  } finally {
    globalThis.fetch = originalFetch;
  }
});

test("request effect handles missing form and target without crashing", async () => {
  const module = moduleFrom({
    start: () => ({
      phase: "busy",
      effects: [
        request({
          url: "/x",
          form: "#missing",
          target: "#missing",
          onError: "failed",
        }),
      ],
    }),
    failed: () => ({ phase: "failed" }),
  });
  const { root } = mount(module);
  let called = 0;
  const originalFetch = globalThis.fetch;
  globalThis.fetch = (() => {
    called += 1;

    return Promise.resolve({
      ok: true,
      status: 200,
      text: () => Promise.resolve(""),
    } as Response);
  }) as typeof fetch;

  try {
    click(root);
    await new Promise((resolve) => setTimeout(resolve, 0));

    assertEquals(called, 0);
    assertEquals(phaseOf(root), "failed");
  } finally {
    globalThis.fetch = originalFetch;
  }
});

test("history effect pushes then replaces the URL and tolerates no window", () => {
  const history: HistoryEntry[] = [];
  const module = moduleFrom({
    start: () => ({
      phase: "open",
      effects: [historyPush("/one"), historyReplace("/two")],
    }),
  });
  const { root } = mount(module, { history });
  click(root);
  assertEquals(history, [
    { mode: "push", url: "/one" },
    { mode: "replace", url: "/two" },
  ]);

  const noViewRoot = new MockDocument();
  const rootElement = noViewRoot.createElement("div");
  noViewRoot.body.appendChild(rootElement);
  createIsland(module, asElement(rootElement), {}, asDoc(noViewRoot));
  click(rootElement);
  assertEquals(phaseOf(rootElement), "open");
});

test("history effect reports SecurityError without aborting later effects", () => {
  const module = moduleFrom({
    start: () => ({
      phase: "open",
      effects: [
        historyPush("https://other.example/one"),
        historyReplace("https://other.example/two"),
        emitEvent("after-history"),
      ],
    }),
  });
  const { doc, root } = mount(module);
  const view = (doc as unknown as { defaultView?: unknown }).defaultView as {
    history: { pushState: () => void; replaceState: () => void };
  };
  view.history.pushState = () => {
    throw new Error("SecurityError: cross-origin");
  };
  view.history.replaceState = () => {
    throw new Error("SecurityError: cross-origin");
  };
  let emitted = 0;
  root.addEventListener("after-history", () => {
    emitted += 1;
  });
  const errors = capturedErrors(() => click(root));

  assertEquals(phaseOf(root), "open");
  assertEquals(emitted, 1);
  assertEquals(errors.length, 2);
});

test("storage effect sets and removes values in local and session storage", () => {
  const local = makeStorage();
  const session = makeStorage();
  const module = moduleFrom({
    start: () => ({
      phase: "open",
      effects: [
        storageSet("local", "theme", "dark"),
        storageSet("session", "scroll", "20"),
        storageRemove("local", "theme"),
      ],
    }),
  });
  const { root } = mount(module, {
    localStorage: local.storage,
    sessionStorage: session.storage,
  });
  click(root);

  assertEquals(Array.from(local.map.entries()), []);
  assertEquals(Array.from(session.map.entries()), [["scroll", "20"]]);

  const noView = new MockDocument();
  const noViewRoot = noView.createElement("div");
  noView.body.appendChild(noViewRoot);
  createIsland(module, asElement(noViewRoot), {}, asDoc(noView));
  click(noViewRoot);
  assertEquals(phaseOf(noViewRoot), "open");
});

test("storage effect reports errors without crashing", () => {
  const throwing = {
    setItem: () => {
      throw new Error("quota");
    },
    removeItem: () => {
      throw new Error("denied");
    },
  } as unknown as Storage;
  const module = moduleFrom({
    start: () => ({
      phase: "open",
      effects: [
        storageSet("local", "theme", "dark"),
        storageRemove("session", "theme"),
      ],
    }),
  });
  const { root } = mount(module, {
    localStorage: throwing,
    sessionStorage: throwing,
  });
  const errors = capturedErrors(() => click(root));

  assertEquals(phaseOf(root), "open");
  assertEquals(errors.length, 2);
});

test("effects run in order after the render they accompany", () => {
  withMockHtmlElement(() => {
    const order: string[] = [];
    const module = moduleFrom(
      {
        start: () => ({
          phase: "saved",
          effects: [focusOn("#name"), emitEvent("saved", { id: 7 })],
        }),
      },
      () => [h("input", { id: "name", type: "text" })],
    );
    const { root } = mount(module);
    root.addEventListener("saved", (event) => {
      order.push(`emit:${phaseOf(root)}:${(event as CustomEvent).detail.id}`);
    });
    const input = root.querySelector("#name") as unknown as MockElement;
    const originalFocus = input.focus;
    input.focus = () => {
      order.push(`focus:${phaseOf(root)}`);
      originalFocus.call(input);
    };
    click(root);

    assertEquals(order, ["focus:saved", "emit:saved:7"]);
  });
});

type PanelState = { readonly phase: "idle" | "closing" | "closed" };
type PanelMsg = {
  readonly action: string;
  readonly arg?: unknown;
  readonly event?: Event;
};

const panelComponent: TsxComponent<Record<string, never>, PanelState> = {
  name: "panel",
  state: {
    initial: { phase: "idle" },
    variants: [{ phase: "idle" }, { phase: "closing" }, { phase: "closed" }],
  },
  transitions: {
    start: () => ({
      state: { phase: "closing" },
      effects: [after(100, "closed")],
    }),
    closed: ({ state }) =>
      state.phase === "closing" ? { phase: "closed" } : state,
  },
  render: ({ state }) =>
    fragment(
      h("p", { class: "phase" }, state.phase),
      h("button", { type: "button", salt: { click: "start" } }, "go"),
    ),
};

interface PathCase {
  readonly name: string;
  readonly mount: (
    doc: MockDocument,
    root: MockElement,
  ) => {
    readonly state: () => string;
    readonly click: () => void;
    readonly destroy: () => void;
  };
}

function mountComponentPath(
  doc: MockDocument,
  root: MockElement,
): {
  readonly state: () => string;
  readonly click: () => void;
  readonly destroy: () => void;
} {
  const mounted = mountTsxComponent(
    panelComponent,
    asElement(root),
    {},
    { doc: asDoc(doc) },
  );

  return {
    state: () => phaseOf(root),
    click: () => click(root, "button"),
    destroy: () => mounted.destroy(),
  };
}

function mountStaticPath(
  doc: MockDocument,
  root: MockElement,
): {
  readonly state: () => string;
  readonly click: () => void;
  readonly destroy: () => void;
} {
  const module: IslandModule<
    Record<string, never>,
    { readonly state: PanelState },
    PanelMsg
  > = {
    init: () => [{ state: panelComponent.state.initial }, { tag: "none" }],
    update: (msg, model) => {
      const transition = panelComponent.transitions[msg.action];

      if (!transition) {
        return [model, { tag: "none" }];
      }

      const outcome = transitionOutcome(
        transition({
          state: model.state,
          props: {},
          event: msg.event as Event,
        }),
      );

      return [
        outcome.kind === "state" ? { state: outcome.state } : model,
        transitionEvent(outcome),
      ];
    },
    view: (model) => panelComponent.render({ props: {}, state: model.state }),
    listen: () => [
      { tag: "on", event: "click", msg: () => ({ action: "start" }) },
    ],
  };
  const destroy = createIsland(module, asElement(root), {}, asDoc(doc));

  return {
    state: () => phaseOf(root),
    click: () => click(root, "button"),
    destroy: () => destroy(),
  };
}

test.each<PathCase>([
  { name: "mountTsxComponent path", mount: mountComponentPath },
  { name: "generated island module path", mount: mountStaticPath },
])("$name runs after effects identically", ({ mount: mounting }) => {
  vi.useFakeTimers();

  try {
    const doc = new MockDocument();
    setView(doc);
    const root = doc.createElement("div");
    doc.body.appendChild(root);
    const handle = mounting(doc, root);
    assertEquals(handle.state(), "idle");
    handle.click();
    assertEquals(handle.state(), "closing");
    vi.advanceTimersByTime(100);
    assertEquals(handle.state(), "closed");
    handle.destroy();
  } finally {
    vi.useRealTimers();
  }
});

test.each<PathCase>([
  { name: "mountTsxComponent path", mount: mountComponentPath },
  { name: "generated island module path", mount: mountStaticPath },
])("$name clears pending timers on destroy", ({ mount: mounting }) => {
  vi.useFakeTimers();

  try {
    const doc = new MockDocument();
    setView(doc);
    const root = doc.createElement("div");
    doc.body.appendChild(root);
    let renders = 0;
    root.addEventListener("insular:render", () => {
      renders += 1;
    });
    const handle = mounting(doc, root);
    handle.click();
    assertEquals(handle.state(), "closing");
    handle.destroy();
    assertEquals(vi.getTimerCount(), 0);
    const before = renders;
    vi.advanceTimersByTime(100);
    assertEquals(renders, before);
  } finally {
    vi.useRealTimers();
  }
});

type RetentionState = { readonly phase: "idle" | "closing" | "closed" };

const retentionComponent: TsxComponent<
  Record<string, never>,
  RetentionState
> = {
  name: "retention",
  state: {
    initial: { phase: "idle" },
    variants: [{ phase: "idle" }, { phase: "closing" }, { phase: "closed" }],
  },
  transitions: {
    start: () => ({
      state: { phase: "closing" },
      effects: [after(100, "closed")],
    }),
    ping: ({ state }) => state,
    closed: ({ state }) =>
      state.phase === "closing" ? { phase: "closed" } : state,
  },
  render: ({ state }) =>
    fragment(
      h("p", { class: "phase" }, state.phase),
      h(
        "button",
        { type: "button", class: "start", salt: { click: "start" } },
        "start",
      ),
      h(
        "button",
        { type: "button", class: "ping", salt: { click: "ping" } },
        "ping",
      ),
    ),
};

interface RetentionHandle {
  readonly state: () => string;
  readonly click: (selector: string) => void;
  readonly destroy: () => void;
}

function mountRetentionComponent(
  doc: MockDocument,
  root: MockElement,
): RetentionHandle {
  const mounted = mountTsxComponent(
    retentionComponent,
    asElement(root),
    {},
    { doc: asDoc(doc) },
  );

  return {
    state: () => phaseOf(root),
    click: (selector) => click(root, selector),
    destroy: () => mounted.destroy(),
  };
}

function mountRetentionStatic(
  doc: MockDocument,
  root: MockElement,
): RetentionHandle {
  const module: IslandModule<
    Record<string, never>,
    RetentionState,
    PhaseMsg
  > = {
    init: () => [{ phase: "idle" }, { tag: "none" }],
    update: (msg, model) => {
      if (msg.action === "ping") {
        return [model, { tag: "none" }];
      }

      const transition = retentionComponent.transitions[msg.action];

      if (!transition) {
        return [model, { tag: "none" }];
      }

      const outcome = transitionOutcome(
        transition({
          state: model,
          props: {},
          event: msg.event as Event,
        }),
      );

      return [
        outcome.kind === "state" ? outcome.state : model,
        transitionEvent(outcome),
      ];
    },
    view: (model) => retentionComponent.render({ props: {}, state: model }),
    listen: () => [
      {
        tag: "on",
        event: "click",
        msg: (event) => ({
          action: (
            (event.target as Element | null)?.getAttribute?.("class") ?? ""
          ).includes("ping")
            ? "ping"
            : "start",
        }),
      },
    ],
  };
  const destroy = createIsland(module, asElement(root), {}, asDoc(doc));

  return {
    state: () => phaseOf(root),
    click: (selector) => click(root, selector),
    destroy: () => destroy(),
  };
}

const retentionPaths: Array<{
  readonly name: string;
  readonly mount: (doc: MockDocument, root: MockElement) => RetentionHandle;
}> = [
  { name: "mountTsxComponent path", mount: mountRetentionComponent },
  { name: "generated island module path", mount: mountRetentionStatic },
];

test.each(retentionPaths)(
  "$name preserves a pending timer across a no-op message and clears it on unmount",
  ({ mount: mounting }) => {
    vi.useFakeTimers();

    try {
      const doc = new MockDocument();
      setView(doc);
      const root = doc.createElement("div");
      doc.body.appendChild(root);
      const handle = mounting(doc, root);
      handle.click(".start");
      assertEquals(handle.state(), "closing");
      assertEquals(vi.getTimerCount(), 1);
      vi.advanceTimersByTime(50);
      handle.click(".ping");
      assertEquals(handle.state(), "closing");
      assertEquals(vi.getTimerCount(), 1);
      vi.advanceTimersByTime(50);
      assertEquals(handle.state(), "closed");
      assertEquals(vi.getTimerCount(), 0);
      handle.destroy();

      const destroyDoc = new MockDocument();
      setView(destroyDoc);
      const destroyRoot = destroyDoc.createElement("div");
      destroyDoc.body.appendChild(destroyRoot);
      let renders = 0;
      destroyRoot.addEventListener("insular:render", () => {
        renders += 1;
      });
      const destroyed = mounting(destroyDoc, destroyRoot);
      destroyed.click(".start");
      destroyed.click(".ping");
      assertEquals(vi.getTimerCount(), 1);
      destroyed.destroy();
      assertEquals(vi.getTimerCount(), 0);
      const before = renders;
      vi.advanceTimersByTime(100);
      assertEquals(renders, before);
    } finally {
      vi.useRealTimers();
    }
  },
);
