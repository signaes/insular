/**
 * Tests for the island runtime.
 *
 * @module
 */

import { assert, assertEquals } from "./assert.ts";
import { h } from "../src/vdom.ts";
import {
  animationFrame,
  createIsland,
  emit,
  interval,
  type IslandModule,
  none,
  on,
  task,
} from "../src/island.ts";
import { MockDocument, MockElement } from "./dom-mock.ts";

function asDoc(doc: MockDocument): Document {
  return doc as unknown as Document;
}

function asElement(el: MockElement): Element {
  return el as unknown as Element;
}

Deno.test("createIsland mounts initial view", () => {
  const doc = new MockDocument();
  const root = doc.createElement("div");

  interface Props {}
  interface Model {}
  type Msg = never;

  const module: IslandModule<Props, Model, Msg> = {
    init: () => [{}, none()],
    update: (_msg, model) => [model, none()],
    view: () => h("p", {}, "hello island"),
  };

  createIsland(module, asElement(root), {}, asDoc(doc));

  assertEquals(root.textContent, "hello island");
});

Deno.test("createIsland re-renders on send", () => {
  const doc = new MockDocument();
  const root = doc.createElement("div");

  interface Props {}
  interface Model {
    count: number;
  }
  type Msg = { type: "inc" };

  const module: IslandModule<Props, Model, Msg> = {
    init: () => [{ count: 0 }, none()],
    update: (_msg, model) => [{ count: model.count + 1 }, none()],
    view: (model, send) =>
      h(
        "button",
        { onclick: () => send({ type: "inc" }) },
        String(model.count),
      ),
  };

  createIsland(module, asElement(root), {}, asDoc(doc));

  const button = root.querySelector("button") as MockElement;
  assertEquals(root.textContent, "0");

  button.dispatchEvent(new Event("click"));
  assertEquals(root.textContent, "1");

  button.dispatchEvent(new Event("click"));
  assertEquals(root.textContent, "2");
});

Deno.test("createIsland runs IslandEvent.task", async () => {
  const doc = new MockDocument();
  const root = doc.createElement("div");

  interface Props {}
  interface Model {
    ready: boolean;
  }
  type Msg = { type: "ready" };

  const module: IslandModule<Props, Model, Msg> = {
    init: () => [
      { ready: false },
      task((send) => {
        send({ type: "ready" });
        return Promise.resolve();
      }),
    ],
    update: (_msg, model) => [{ ready: true }, none()],
    view: (model) => h("span", {}, model.ready ? "ready" : "waiting"),
  };

  createIsland(module, asElement(root), {}, asDoc(doc));

  // Wait for the microtask from the task event to settle.
  await new Promise((resolve) => setTimeout(resolve, 0));

  assertEquals(root.textContent, "ready");
});

Deno.test("createIsland emits custom events", () => {
  const doc = new MockDocument();
  const root = doc.createElement("div");
  let captured: unknown = null;

  root.addEventListener("ping", (event) => {
    captured = (event as CustomEvent).detail;
  });

  interface Props {}
  interface Model {}
  type Msg = { type: "ping" };

  const module: IslandModule<Props, Model, Msg> = {
    init: () => [{}, none()],
    update: (_msg, model) => [model, emit("ping", { value: 42 })],
    view: (_model, send) =>
      h("button", { onclick: () => send({ type: "ping" }) }, "ping"),
  };

  createIsland(module, asElement(root), {}, asDoc(doc));

  const button = root.querySelector("button") as MockElement;
  button.dispatchEvent(new Event("click"));

  assertEquals(captured, { value: 42 });
});

Deno.test("createIsland attaches Listen.on subscriptions", () => {
  const doc = new MockDocument();
  const root = doc.createElement("div");

  interface Props {}
  interface Model {
    count: number;
  }
  type Msg = { type: "inc" };

  const module: IslandModule<Props, Model, Msg> = {
    init: () => [{ count: 0 }, none()],
    update: (_msg, model) => [{ count: model.count + 1 }, none()],
    view: (model) => h("p", {}, String(model.count)),
    listen: () => [on("click", () => ({ type: "inc" }))],
  };

  createIsland(module, asElement(root), {}, asDoc(doc));

  assertEquals(root.textContent, "0");
  root.dispatchEvent(new Event("click"));
  assertEquals(root.textContent, "1");
});

Deno.test("createIsland attaches delegated Listen.on subscriptions", () => {
  const doc = new MockDocument();
  const root = doc.createElement("div");

  interface Props {}
  interface Model {
    count: number;
  }
  type Msg = { type: "inc" };

  const module: IslandModule<Props, Model, Msg> = {
    init: () => [{ count: 0 }, none()],
    update: (_msg, model) => [{ count: model.count + 1 }, none()],
    view: (model) => h("button", { class: "inc" }, String(model.count)),
    listen: () => [on("click", ".inc", () => ({ type: "inc" }))],
  };

  createIsland(module, asElement(root), {}, asDoc(doc));

  const button = root.querySelector(".inc") as MockElement;
  assertEquals(root.textContent, "0");
  button.dispatchEvent(new Event("click", { bubbles: true }));
  assertEquals(root.textContent, "1");
});

Deno.test("createIsland attaches interval subscriptions", async () => {
  const doc = new MockDocument();
  const root = doc.createElement("div");

  interface Props {}
  interface Model {
    count: number;
  }
  type Msg = { type: "tick" };

  const module: IslandModule<Props, Model, Msg> = {
    init: () => [{ count: 0 }, none()],
    update: (_msg, model) => [{ count: model.count + 1 }, none()],
    view: (model) => h("p", {}, String(model.count)),
    listen: () => [interval(20, { type: "tick" })],
  };

  createIsland(module, asElement(root), {}, asDoc(doc));

  await new Promise((resolve) => setTimeout(resolve, 55));

  // The count should be at least 2; exact value depends on scheduler timing.
  const count = Number(root.textContent);
  assert(count >= 2, `expected at least 2 ticks, got ${count}`);
});

Deno.test("animation frame subscription is scheduled", async () => {
  // Deno does not provide requestAnimationFrame, so polyfill it for this test.
  if (typeof requestAnimationFrame === "undefined") {
    // deno-lint-ignore no-explicit-any
    (globalThis as unknown as Record<string, unknown>).requestAnimationFrame = (
      callback: FrameRequestCallback,
    ) => setTimeout(callback, 16);
  }

  const doc = new MockDocument();
  const root = doc.createElement("div");

  interface Props {}
  interface Model {
    count: number;
  }
  type Msg = { type: "frame" };

  const module: IslandModule<Props, Model, Msg> = {
    init: () => [{ count: 0 }, none()],
    update: (_msg, model) => [{ count: model.count + 1 }, none()],
    view: (model) => h("p", {}, String(model.count)),
    listen: () => [animationFrame({ type: "frame" })],
  };

  createIsland(module, asElement(root), {}, asDoc(doc));

  await new Promise((resolve) => requestAnimationFrame(resolve));

  assertEquals(root.textContent, "1");
});

Deno.test("multiple islands mount independently", () => {
  const doc = new MockDocument();
  const rootA = doc.createElement("div");
  const rootB = doc.createElement("div");

  interface Props {}
  interface Model {
    value: string;
  }
  type Msg = never;

  const module: IslandModule<Props, Model, Msg> = {
    init: () => [{ value: "A" }, none()],
    update: (_msg, model) => [model, none()],
    view: (model) => h("span", {}, model.value),
  };

  createIsland(module, asElement(rootA), {}, asDoc(doc));

  const moduleB: IslandModule<Props, Model, Msg> = {
    init: () => [{ value: "B" }, none()],
    update: (_msg, model) => [model, none()],
    view: (model) => h("span", {}, model.value),
  };

  createIsland(moduleB, asElement(rootB), {}, asDoc(doc));

  assertEquals(rootA.textContent, "A");
  assertEquals(rootB.textContent, "B");
});
