const fs = require("fs");
const path = require("path");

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
module.exports = { h, renderNode, normalizeCore };

globalThis.h = h;
globalThis.ChevronRight = (props) => h("svg", { class: props.class, "aria-hidden": "true" });
const { SidebarTreeItem: StatusRow } = require("../out/StatusRow.js");
const treeItemVariants = StatusRow.state.variants;
const fixtures = {
  default: { label: "Características", lines: ["Aprox. 90cm", "Cordão de algodão trançado", "Vasos: 15cm – 25cm"] },
  empty: { label: "Características", lines: [] },
};
const baseProps = { catalogSlug: "jardim", productSlug: "suporte-de-planta-basico" };

function variantName(state) {
  if (state.kind === "collapsed") return "collapsed";
  return state.focusedLeaf === null ? "expanded" : `expanded-focus-${state.focusedLeaf}`;
}
function cellName(fixtureName, state) {
  // spike-001 names cells fixture__state where state is the two declared variants
  return `${fixtureName}__${state.kind === "collapsed" ? "collapsed" : "expanded"}`;
}

const outDir = path.join(__dirname, "..", "out", "cells");
fs.mkdirSync(outDir, { recursive: true });
const referenceDir = path.join(__dirname, "..", "..", "001-props-state-matrix", "components", "tests", "status-row");
const results = [];
let ok = true;
for (const [fixtureName, fixture] of Object.entries(fixtures)) {
  for (const state of [
    { kind: "collapsed" },
    { kind: "expanded", focusedLeaf: null },
  ]) {
    const props = { ...baseProps, ...fixture };
    const html = renderNode(StatusRow.render({ props, state }));
    const cell = cellName(fixtureName, state);
    fs.writeFileSync(path.join(outDir, `${cell}.html`), html + "\n");
    const reference = fs.readFileSync(path.join(referenceDir, `${cell}.snapshot.html`), "utf8");
    const match = normalizeCore(html) === normalizeCore(reference);
    console.log(`${match ? "PASS" : "FAIL"} cell ${cell} matches spike-001 core markup`);
    if (!match) {
      ok = false;
      console.log("actual:   ", normalizeCore(html));
      console.log("expected: ", normalizeCore(reference));
    }
  }
}
// salt and bridge attributes emitted from TSX props
const expanded = StatusRow.render({
  props: { ...baseProps, ...fixtures.default },
  state: { kind: "expanded", focusedLeaf: 0 },
});
const expandedHtml = renderNode(expanded);
for (const [label, needle] of [
  ["salt click attribute", "data-insular-salt-click="],
  ["bridge link attribute", "data-insular-bridge-link="],
  ["focused leaf class", "sidebar-tree-leaf-link--focus"],
  ["aria-expanded true", 'aria-expanded="true"'],
]) {
  const passed = expandedHtml.includes(needle);
  console.log(`${passed ? "PASS" : "FAIL"} TSX output carries ${label}`);
  if (!passed) ok = false;
}

// transition closure: every variant x transition yields a valid state or bridge command
function validState(s) {
  if (s && s.kind === "collapsed") return true;
  if (s && s.kind === "expanded") return s.focusedLeaf === null || (Number.isInteger(s.focusedLeaf) && s.focusedLeaf >= 0);
  return false;
}
const fakeEvent = { currentTarget: { dataset: { index: "1" } } };
for (const state of treeItemVariants) {
  for (const [name, transition] of Object.entries(StatusRow.transitions)) {
    const result = transition({ state, props: { ...baseProps, ...fixtures.default }, event: fakeEvent });
    const okResult = validState(result) || (result && result.bridge && result.bridge.target === "#admin-editor");
    if (!okResult) {
      console.log(`FAIL transition ${name} from ${JSON.stringify(state)} -> ${JSON.stringify(result)}`);
      ok = false;
    }
  }
}
console.log(ok ? "PASS transition closure for all variants x transitions" : "FAIL transition closure");

// end-to-end interaction: initial -> toggle -> renders expanded cell
const initial = StatusRow.state.initial;
const toggled = StatusRow.transitions.toggle({ state: initial, props: { ...baseProps, ...fixtures.default }, event: fakeEvent });
const toggledHtml = renderNode(StatusRow.render({ props: { ...baseProps, ...fixtures.default }, state: toggled }));
const expandedRef = fs.readFileSync(path.join(referenceDir, "default__expanded.snapshot.html"), "utf8");
const interactionOk = normalizeCore(toggledHtml) === normalizeCore(expandedRef);
console.log(`${interactionOk ? "PASS" : "FAIL"} toggle from initial renders the expanded cell`);
if (!interactionOk) ok = false;
// descriptor metadata exposed by defineComponent
for (const [label, passed] of [
  ["descriptor name", StatusRow.name === "sidebar-tree-item"],
  ["descriptor state variants", treeItemVariants.length === 4],
  ["descriptor transitions", Object.keys(StatusRow.transitions).join(",") === "toggle,focusLeaf,openDetails"],
]) {
  console.log(`${passed ? "PASS" : "FAIL"} ${label}`);
  if (!passed) ok = false;
}
process.exit(ok ? 0 : 1);
