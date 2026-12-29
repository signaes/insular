import fs from "node:fs";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(here, "..");

function esc(value) {
  return String(value).replace(/&/g, "&amp;").replace(/"/g, "&quot;").replace(/</g, "&lt;").replace(/>/g, "&gt;");
}
function attr(name, value) {
  if (value === undefined || value === null || value === false) return "";
  return ` ${name}="${esc(value)}"`;
}
function h(tag, props, ...children) {
  if (typeof tag === "function") return tag(props || {});
  return { tag, props: props || {}, children: children.flat(Infinity) };
}
function renderNode(node) {
  if (node === null || node === undefined || node === false || node === true) return "";
  if (typeof node === "string" || typeof node === "number") return esc(node);
  if (Array.isArray(node)) return node.map(renderNode).join("");
  const { tag, props, children } = node;
  let attrs = "";
  for (const [key, value] of Object.entries(props)) {
    if (key === "children") continue;
    if (key === "class") {
      const cls = Array.isArray(value) ? value.filter(Boolean).join(" ") : value;
      attrs += attr("class", cls);
    } else if (key === "salt" && value && typeof value === "object") {
      for (const [event, action] of Object.entries(value)) {
        const spec = typeof action === "string" ? { a: [action] } : { a: [action.click, action.arg || {}] };
        attrs += attr(`data-insular-salt-${event}`, JSON.stringify(spec));
      }
    } else if (key === "bridge" && value && typeof value === "object") {
      attrs += attr("data-insular-bridge-link", JSON.stringify(value));
    } else {
      attrs += attr(key, value);
    }
  }
  const inner = renderNode(children);
  if (tag === "input" || tag === "img" || tag === "br") return `<${tag}${attrs} />`;
  return `<${tag}${attrs}>${inner}</${tag}>`;
}
function normalizeCore(html) {
  return html
    .replace(/\s+data-insular-[a-z-]+="[^"]*"/g, "")
    .replace(/>\s+</g, "><")
    .replace(/\s+/g, " ")
    .trim();
}

globalThis.h = h;
const runtimeName = typeof Deno !== "undefined" ? "deno" : "node";
const mod = await import(pathToFileURL(path.join(root, "out", "StatusRow.js")).href);
const StatusRow = mod.SidebarTreeItem;
const variants = StatusRow.state.variants;
const fixtures = {
  default: { label: "Características", lines: ["Aprox. 90cm", "Cordão de algodão trançado", "Vasos: 15cm – 25cm"] },
  empty: { label: "Características", lines: [] },
};
const baseProps = { catalogSlug: "jardim", productSlug: "suporte-de-planta-basico" };
const referenceDir = path.join(root, "..", "001-props-state-matrix", "components", "tests", "status-row");
const outCells = path.join(root, "out", "cells");
fs.mkdirSync(outCells, { recursive: true });
let ok = true;
for (const [fixtureName, fixture] of Object.entries(fixtures)) {
  for (const state of [{ kind: "collapsed" }, { kind: "expanded", focusedLeaf: null }]) {
    const props = { ...baseProps, ...fixture };
    const html = renderNode(StatusRow.render({ props, state }));
    const cell = `${fixtureName}__${state.kind}`;
    fs.writeFileSync(path.join(outCells, `${cell}.html`), html + "\n");
    const reference = fs.readFileSync(path.join(referenceDir, `${cell}.snapshot.html`), "utf8");
    const match = normalizeCore(html) === normalizeCore(reference);
    console.log(`${match ? "PASS" : "FAIL"} [${runtimeName}] cell ${cell} matches spike-001 core markup`);
    if (!match) ok = false;
  }
}
const expandedHtml = renderNode(StatusRow.render({
  props: { ...baseProps, ...fixtures.default },
  state: { kind: "expanded", focusedLeaf: 0 },
}));
for (const [label, needle] of [
  ["salt click attribute", "data-insular-salt-click="],
  ["bridge link attribute", "data-insular-bridge-link="],
  ["focused leaf class", "sidebar-tree-leaf-link--focus"],
  ["aria-expanded true", 'aria-expanded="true"'],
]) {
  const passed = expandedHtml.includes(needle);
  console.log(`${passed ? "PASS" : "FAIL"} [${runtimeName}] TSX output carries ${label}`);
  if (!passed) ok = false;
}
function validState(s) {
  if (s && s.kind === "collapsed") return true;
  if (s && s.kind === "expanded") return s.focusedLeaf === null || (Number.isInteger(s.focusedLeaf) && s.focusedLeaf >= 0);
  return false;
}
const fakeEvent = { currentTarget: { dataset: { index: "1" } } };
for (const state of variants) {
  for (const [name, transition] of Object.entries(StatusRow.transitions)) {
    const result = transition({ state, props: { ...baseProps, ...fixtures.default }, event: fakeEvent });
    if (!(validState(result) || (result && result.bridge && result.bridge.target === "#admin-editor"))) {
      console.log(`FAIL [${runtimeName}] transition ${name} from ${JSON.stringify(state)}`);
      ok = false;
    }
  }
}
console.log(ok ? `PASS [${runtimeName}] transition closure for all variants x transitions` : `FAIL [${runtimeName}] transition closure`);
const initial = StatusRow.state.initial;
const toggled = StatusRow.transitions.toggle({ state: initial, props: { ...baseProps, ...fixtures.default }, event: fakeEvent });
const toggledHtml = renderNode(StatusRow.render({ props: { ...baseProps, ...fixtures.default }, state: toggled }));
const expandedRef = fs.readFileSync(path.join(referenceDir, "default__expanded.snapshot.html"), "utf8");
const interactionOk = normalizeCore(toggledHtml) === normalizeCore(expandedRef);
console.log(`${interactionOk ? "PASS" : "FAIL"} [${runtimeName}] toggle from initial renders the expanded cell`);
if (!interactionOk) ok = false;
for (const [label, passed] of [
  ["descriptor name", StatusRow.name === "sidebar-tree-item"],
  ["descriptor state variants", variants.length === 4],
  ["descriptor transitions", Object.keys(StatusRow.transitions).join(",") === "toggle,focusLeaf,openDetails"],
]) {
  console.log(`${passed ? "PASS" : "FAIL"} [${runtimeName}] ${label}`);
  if (!passed) ok = false;
}
if (!ok) process.exit(1);
