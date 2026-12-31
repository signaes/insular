/**
 * Tests for bridge form encoding, swapping and submission.
 *
 * @module
 */

import { assertEquals } from "./assert.ts";
import {
  encodeBridgeForm,
  findCsrfToken,
  submitBridge,
  swapBridgeHtml,
  updateHistoryUrl,
} from "../src/bridge.ts";
import { MockDocument, MockElement, MockEvent } from "./dom-mock.ts";

function asElement(el: MockElement): Element {
  return el as unknown as Element;
}

function asDoc(doc: MockDocument): Document {
  return doc as unknown as Document;
}

test("findCsrfToken reads input and meta tokens and ignores others", () => {
  const doc = new MockDocument();
  const root = doc.createElement("div");
  const other = doc.createElement("input");
  other.setAttribute("name", "other");
  other.setAttribute("value", "no");
  root.appendChild(other);
  assertEquals(findCsrfToken(asElement(root)), null);
  assertEquals(findCsrfToken(asElement(doc.body)), null);
  const token = doc.createElement("input");
  token.setAttribute("name", "csrf_token");
  token.setAttribute("value", "secret");
  root.appendChild(token);
  assertEquals(findCsrfToken(asElement(root)), "secret");

  const metaDoc = new MockDocument();
  const meta = metaDoc.createElement("meta");
  meta.setAttribute("name", "csrf-token");
  meta.setAttribute("content", "meta-secret");
  metaDoc.body.appendChild(meta);
  assertEquals(findCsrfToken(asElement(metaDoc.body)), "meta-secret");
});

test("encodeBridgeForm appends csrf token without overriding fields", () => {
  const params = encodeBridgeForm({ title: "A b", count: "2" }, "token");
  assertEquals(params.toString(), "title=A+b&count=2&csrf_token=token");
  const provided = encodeBridgeForm({ csrf_token: "given" }, "other");
  assertEquals(provided.toString(), "csrf_token=given");
  assertEquals(encodeBridgeForm(undefined).toString(), "");
});

test("encodeBridgeForm preserves repeated form field names", () => {
  const params = encodeBridgeForm(undefined, "token", [
    ["tag", "a"],
    ["lang", "en"],
    ["tag", "b"],
    ["lang", "es"],
  ]);
  assertEquals(
    params.toString(),
    "tag=a&lang=en&tag=b&lang=es&csrf_token=token",
  );
  const provided = encodeBridgeForm(undefined, "other", [
    ["csrf_token", "given"],
  ]);
  assertEquals(provided.toString(), "csrf_token=given");
});

test("swapBridgeHtml applies each swap mode", () => {
  const doc = new MockDocument();
  const target = doc.createElement("div");
  doc.body.appendChild(target);
  swapBridgeHtml(asElement(target), "<p>one</p>", "innerHTML");
  assertEquals(target.innerHTML, "<p>one</p>");
  swapBridgeHtml(asElement(target), "<p>two</p>", "outerHTML");
  assertEquals(doc.body.innerHTML.includes("<p>two</p>"), true);
  swapBridgeHtml(asElement(target), "<span>x</span>", "append");
  assertEquals(target.innerHTML.includes("<span>x</span>"), true);
  swapBridgeHtml(asElement(target), "<span>y</span>", "prepend");
  swapBridgeHtml(asElement(target), "<span>z</span>", "none");
  assertEquals(target.innerHTML.includes("<span>y</span>"), true);
});

test("submitBridge posts urlencoded data with csrf and swaps response", async () => {
  const doc = new MockDocument();
  const root = doc.createElement("div");
  doc.body.appendChild(root);
  const panel = doc.createElement("div");
  panel.setAttribute("id", "panel");
  root.appendChild(panel);
  doc.body.appendChild(panel);
  const renders: number[] = [];
  panel.addEventListener("insular:render", () => renders.push(1));
  let capturedUrl = "";
  let capturedInit: RequestInit | undefined;
  const fetchImpl = ((url: RequestInfo | URL, init?: RequestInit) => {
    capturedUrl = String(url);
    capturedInit = init;
    return Promise.resolve({
      ok: true,
      status: 200,
      text: () => Promise.resolve("<p>saved</p>"),
    } as Response);
  }) as typeof fetch;
  const ok = await submitBridge(
    { target: "#panel", swap: "innerHTML", history: "push", url: "/save" },
    { doc: asDoc(doc), fetchImpl, data: { title: "Novo" }, csrfToken: "tok" },
  );
  assertEquals(ok, true);
  assertEquals(capturedUrl, "/save");

  if (!capturedInit) {
    throw new Error("expected fetch call");
  }

  assertEquals(capturedInit.method, "POST");
  assertEquals(capturedInit.body, "title=Novo&csrf_token=tok");
  assertEquals(
    (capturedInit.headers as Record<string, string>)["X-Insular-Bridge"],
    "1",
  );
  assertEquals(panel.innerHTML, "<p>saved</p>");
  assertEquals(renders.length, 1);
});

test("submitBridge reports failures and missing targets", async () => {
  const doc = new MockDocument();
  const root = doc.createElement("div");
  doc.body.appendChild(root);
  const panel = doc.createElement("div");
  panel.setAttribute("id", "panel");
  root.appendChild(panel);
  doc.body.appendChild(panel);
  const errors: unknown[] = [];
  panel.addEventListener("insular:bridge-error", (event) => {
    errors.push((event as CustomEvent).detail);
  });
  const failing = (() =>
    Promise.resolve({
      ok: false,
      status: 500,
      text: () => Promise.resolve(""),
    } as Response)) as typeof fetch;
  const failed = await submitBridge(
    { target: "#panel", swap: "innerHTML", history: "none", url: "/save" },
    { doc: asDoc(doc), fetchImpl: failing },
  );
  assertEquals(failed, false);
  assertEquals(errors.length, 1);
  assertEquals(
    await submitBridge(
      { target: "#missing", swap: "innerHTML", history: "none", url: "/save" },
      { doc: asDoc(doc), fetchImpl: failing },
    ),
    false,
  );
  const throwing = (() => Promise.reject(new Error("offline"))) as typeof fetch;
  const failedOffline = await submitBridge(
    { target: "#panel", swap: "innerHTML", history: "none", url: "/save" },
    { doc: asDoc(doc), fetchImpl: throwing },
  );
  assertEquals(failedOffline, false);
  assertEquals(errors.length, 2);
  void MockEvent;
});

test("updateHistoryUrl pushes, replaces and ignores none or missing windows", () => {
  const calls: Array<[string, string]> = [];
  const doc = new MockDocument();
  (doc as unknown as { defaultView?: unknown }).defaultView = {
    history: {
      pushState: (_state: unknown, _title: string, url: string) =>
        calls.push(["push", url]),
      replaceState: (_state: unknown, _title: string, url: string) =>
        calls.push(["replace", url]),
    },
  };
  updateHistoryUrl(asDoc(doc), "/one", "push");
  updateHistoryUrl(asDoc(doc), "/two", "replace");
  updateHistoryUrl(asDoc(doc), "/three", "none");
  updateHistoryUrl(asDoc(doc), "", "push");
  assertEquals(calls, [
    ["push", "/one"],
    ["replace", "/two"],
  ]);

  updateHistoryUrl(asDoc(new MockDocument()), "/x", "push");
  assertEquals(calls.length, 2);
});

test("updateHistoryUrl reports SecurityError without throwing", () => {
  const doc = new MockDocument();
  (doc as unknown as { defaultView?: unknown }).defaultView = {
    history: {
      pushState: () => {
        throw new Error("SecurityError: push");
      },
      replaceState: () => {
        throw new Error("SecurityError: replace");
      },
    },
  };
  const errors: string[] = [];
  const original = console.error;
  console.error = (...args: unknown[]) => {
    errors.push(args.map(String).join(" "));
  };

  try {
    updateHistoryUrl(asDoc(doc), "https://other.example/one", "push");
    updateHistoryUrl(asDoc(doc), "https://other.example/two", "replace");
  } finally {
    console.error = original;
  }

  assertEquals(errors.length, 2);
});

test("submitBridge sends GET data as a query string and keeps replace history", async () => {
  const doc = new MockDocument();
  const panel = doc.createElement("div");
  panel.setAttribute("id", "panel");
  doc.body.appendChild(panel);
  const calls: Array<[string, string]> = [];
  (doc as unknown as { defaultView?: unknown }).defaultView = {
    history: {
      pushState: () => calls.push(["push", ""]),
      replaceState: (_state: unknown, _title: string, url: string) =>
        calls.push(["replace", url]),
    },
  };
  let capturedUrl = "";
  let capturedInit: RequestInit | undefined;
  const fetchImpl = ((url: RequestInfo | URL, init?: RequestInit) => {
    capturedUrl = String(url);
    capturedInit = init;
    return Promise.resolve({
      ok: true,
      status: 200,
      text: () => Promise.resolve("<p>found</p>"),
    } as Response);
  }) as typeof fetch;
  const ok = await submitBridge(
    {
      target: "#panel",
      swap: "innerHTML",
      history: "push",
      url: "/search?q=1",
    },
    {
      doc: asDoc(doc),
      fetchImpl,
      method: "GET",
      history: "replace",
      data: { q: "a b", page: "2" },
      csrfToken: "tok",
    },
  );
  assertEquals(ok, true);
  assertEquals(capturedUrl, "/search?q=1&q=a+b&page=2&csrf_token=tok");
  assertEquals(capturedInit?.method, "GET");
  assertEquals(capturedInit?.body, undefined);
  assertEquals(calls, [["replace", "/search?q=1"]]);
});
