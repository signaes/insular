/**
 * Tests for transition effect constructors and result normalization.
 *
 * @module
 */

import { assertEquals } from "./assert.ts";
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
  submitForm,
} from "../src/effects.ts";
import type { Effect } from "../src/effects.ts";
import {
  effectEvents,
  transitionEvent,
  transitionOutcome,
} from "../src/component.ts";

interface ConstructorCase {
  readonly name: string;
  readonly actual: Effect;
  readonly expected: Effect;
}

test.each<ConstructorCase>([
  {
    name: "focusOn builds a focus effect",
    actual: focusOn("#name"),
    expected: { t: "focus", selector: "#name" },
  },
  {
    name: "focusOn includes select when requested",
    actual: focusOn("#name", { select: true }),
    expected: { t: "focus", selector: "#name", select: true },
  },
  {
    name: "focusOn omits a falsy select flag",
    actual: focusOn("#name", { select: false }),
    expected: { t: "focus", selector: "#name" },
  },
  {
    name: "scrollIntoView defaults the block",
    actual: scrollIntoView("#panel"),
    expected: { t: "scrollIntoView", selector: "#panel" },
  },
  {
    name: "scrollIntoView includes block when given",
    actual: scrollIntoView("#panel", { block: "center" }),
    expected: { t: "scrollIntoView", selector: "#panel", block: "center" },
  },
  {
    name: "after builds an action timer",
    actual: after(140, "closed"),
    expected: { t: "after", ms: 140, action: "closed" },
  },
  {
    name: "after carries an argument",
    actual: after(0, "closed", { id: "x" }),
    expected: { t: "after", ms: 0, action: "closed", arg: { id: "x" } },
  },
  {
    name: "after keeps a null argument",
    actual: after(10, "closed", null),
    expected: { t: "after", ms: 10, action: "closed", arg: null },
  },
  {
    name: "animationEnd builds a one-shot animation effect",
    actual: animationEnd(".panel", "closed"),
    expected: { t: "animationend", selector: ".panel", action: "closed" },
  },
  {
    name: "request builds a request effect",
    actual: request({ url: "/save", target: "#panel" }),
    expected: { t: "request", url: "/save", target: "#panel" },
  },
  {
    name: "request keeps optional bridge fields",
    actual: request({
      url: "/save",
      method: "POST",
      form: "#edit",
      target: "#panel",
      swap: "outerHTML",
      history: "replace",
      onDone: "saved",
      onError: "failed",
    }),
    expected: {
      t: "request",
      url: "/save",
      method: "POST",
      form: "#edit",
      target: "#panel",
      swap: "outerHTML",
      history: "replace",
      onDone: "saved",
      onError: "failed",
    },
  },
  {
    name: "submitForm aliases request",
    actual: submitForm({ url: "/save", target: "#panel" }),
    expected: { t: "request", url: "/save", target: "#panel" },
  },
  {
    name: "historyPush builds a push effect",
    actual: historyPush("/next"),
    expected: { t: "history", url: "/next", mode: "push" },
  },
  {
    name: "historyReplace builds a replace effect",
    actual: historyReplace("/next"),
    expected: { t: "history", url: "/next", mode: "replace" },
  },
  {
    name: "storageSet writes session storage",
    actual: storageSet("session", "scroll", "20"),
    expected: {
      t: "storage",
      area: "session",
      op: "set",
      key: "scroll",
      value: "20",
    },
  },
  {
    name: "storageSet writes local storage",
    actual: storageSet("local", "theme", "dark"),
    expected: {
      t: "storage",
      area: "local",
      op: "set",
      key: "theme",
      value: "dark",
    },
  },
  {
    name: "storageRemove removes from session storage",
    actual: storageRemove("session", "scroll"),
    expected: { t: "storage", area: "session", op: "remove", key: "scroll" },
  },
  {
    name: "storageRemove removes from local storage",
    actual: storageRemove("local", "theme"),
    expected: { t: "storage", area: "local", op: "remove", key: "theme" },
  },
  {
    name: "emitEvent builds an emit effect",
    actual: emitEvent("save", { id: 1 }),
    expected: { t: "emit", name: "save", detail: { id: 1 } },
  },
  {
    name: "emitEvent omits an absent detail",
    actual: emitEvent("save"),
    expected: { t: "emit", name: "save" },
  },
])("$name", ({ actual, expected }) => {
  assertEquals(actual, expected);
});

test("transitionOutcome recognizes plain state, state wrapper and bridge wrapper", () => {
  const plain = transitionOutcome({ kind: "idle", count: 0 } as const);
  assertEquals(plain, {
    kind: "state",
    state: { kind: "idle", count: 0 },
    effects: [],
  });

  const withEffects = transitionOutcome({
    state: { kind: "open" },
    effects: [focusOn("#name")],
  });
  assertEquals(withEffects, {
    kind: "state",
    state: { kind: "open" },
    effects: [focusOn("#name")],
  });

  const bridge = transitionOutcome({
    bridge: { target: "#panel", swap: "innerHTML", history: "push" },
    effects: [emitEvent("saved")],
  });
  assertEquals(bridge, {
    kind: "bridge",
    bridge: { target: "#panel", swap: "innerHTML", history: "push" },
    effects: [emitEvent("saved")],
  });

  const bridgeWithoutEffects = transitionOutcome({
    bridge: { target: "#panel", swap: "innerHTML", history: "none" },
  });
  assertEquals(bridgeWithoutEffects, {
    kind: "bridge",
    bridge: { target: "#panel", swap: "innerHTML", history: "none" },
    effects: [],
  });
});

test("transitionOutcome tolerates malformed effects arrays", () => {
  assertEquals(
    transitionOutcome({
      state: "ready",
      effects: "not-array",
    } as unknown as { state: string; effects?: readonly Effect[] }),
    { kind: "state", state: "ready", effects: [] },
  );
  assertEquals(
    transitionOutcome({
      bridge: { target: "#p", swap: "innerHTML", history: "none" },
      effects: null,
    } as unknown as {
      bridge: { target: string; swap: string; history: string };
      effects?: readonly Effect[];
    }),
    {
      kind: "bridge",
      bridge: { target: "#p", swap: "innerHTML", history: "none" },
      effects: [],
    },
  );
  assertEquals(
    transitionOutcome({
      state: "ready",
      effects: [
        { t: "bogus" },
        null,
        7,
        focusOn("#a"),
      ] as unknown as readonly Effect[],
    } as unknown as { state: string; effects?: readonly Effect[] }),
    {
      kind: "state",
      state: "ready",
      effects: [
        { t: "bogus" },
        null,
        7,
        focusOn("#a"),
      ] as unknown as readonly Effect[],
    },
  );
});

interface EventMappingCase {
  readonly name: string;
  readonly effect: Effect;
  readonly expectedTag: string;
  readonly expectedFields: Record<string, unknown>;
}

test.each<EventMappingCase>([
  {
    name: "focus maps selector and select",
    effect: focusOn("#name", { select: true }),
    expectedTag: "focus",
    expectedFields: { selector: "#name", select: true },
  },
  {
    name: "scrollIntoView maps selector and block",
    effect: scrollIntoView("#panel", { block: "center" }),
    expectedTag: "scrollIntoView",
    expectedFields: { selector: "#panel", block: "center" },
  },
  {
    name: "after maps to a follow-up message",
    effect: after(140, "closed", { id: "x" }),
    expectedTag: "after",
    expectedFields: { ms: 140, msg: { action: "closed", arg: { id: "x" } } },
  },
  {
    name: "animationend maps to a follow-up message",
    effect: animationEnd(".panel", "closed"),
    expectedTag: "animationend",
    expectedFields: { selector: ".panel", msg: { action: "closed" } },
  },
  {
    name: "emit maps name and detail",
    effect: emitEvent("saved", { ok: true }),
    expectedTag: "emit",
    expectedFields: { name: "saved", detail: { ok: true } },
  },
  {
    name: "history maps url and mode",
    effect: historyPush("/next"),
    expectedTag: "history",
    expectedFields: { url: "/next", mode: "push" },
  },
  {
    name: "storage maps area op key and value",
    effect: storageSet("local", "theme", "dark"),
    expectedTag: "storage",
    expectedFields: {
      area: "local",
      op: "set",
      key: "theme",
      value: "dark",
    },
  },
])("$name", ({ effect, expectedTag, expectedFields }) => {
  const event = effectEvents([effect]) as unknown as Record<string, unknown>;
  assertEquals(event.tag, expectedTag);
  for (const [key, value] of Object.entries(expectedFields)) {
    assertEquals(event[key], value);
  }
});

test("effectEvents returns none for empty or malformed effects", () => {
  assertEquals(effectEvents([]), { tag: "none" });
  assertEquals(
    effectEvents([null, 3, { t: "unknown" }] as unknown as Effect[]),
    { tag: "none" },
  );
});

test("effectEvents maps request fields with defaults and follow-up messages", () => {
  const event = effectEvents([
    request({
      url: "/save",
      target: "#panel",
      form: "#edit",
      method: "POST",
      history: "push",
      onDone: "saved",
      onError: "failed",
    }),
  ]) as unknown as Record<string, unknown>;
  assertEquals(event.tag, "request");
  assertEquals(event.url, "/save");
  assertEquals(event.target, "#panel");
  assertEquals(event.form, "#edit");
  assertEquals(event.method, "POST");
  assertEquals(event.history, "push");
  assertEquals(event.done, { action: "saved" });
  assertEquals(event.fail, { action: "failed" });

  const defaults = effectEvents([
    request({ url: "/load", target: "#panel" }),
  ]) as unknown as Record<string, unknown>;
  assertEquals(defaults.swap, "innerHTML");
  assertEquals(defaults.history, "none");
  assertEquals(defaults.done, undefined);
  assertEquals(defaults.fail, undefined);
});

test("transitionEvent folds bridge emission and effects in order", () => {
  const stateOnly = transitionEvent({
    kind: "state",
    state: "open",
    effects: [emitEvent("saved", 1)],
  });
  assertEquals(stateOnly, {
    tag: "emit",
    name: "saved",
    detail: 1,
  });

  const stateNone = transitionEvent({
    kind: "state",
    state: "open",
    effects: [],
  });
  assertEquals(stateNone, { tag: "none" });

  const bridgeOnly = transitionEvent({
    kind: "bridge",
    bridge: { target: "#panel", swap: "innerHTML", history: "none" },
    effects: [],
  });
  assertEquals(bridgeOnly, {
    tag: "emit",
    name: "insular:bridge",
    detail: { target: "#panel", swap: "innerHTML", history: "none" },
  });

  const bridgeWithEffects = transitionEvent({
    kind: "bridge",
    bridge: { target: "#panel", swap: "innerHTML", history: "none" },
    effects: [emitEvent("saved", 1), emitEvent("done", 2)],
  });
  assertEquals(bridgeWithEffects, {
    tag: "batch",
    events: [
      {
        tag: "emit",
        name: "insular:bridge",
        detail: { target: "#panel", swap: "innerHTML", history: "none" },
      },
      {
        tag: "batch",
        events: [
          { tag: "emit", name: "saved", detail: 1 },
          { tag: "emit", name: "done", detail: 2 },
        ],
      },
    ],
  });
});
