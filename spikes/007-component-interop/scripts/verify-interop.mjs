import fs from "node:fs";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { installH, renderNode, normalizeHtml } from "./h.mjs";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const parentRenderedPath = process.argv[2];
let ok = true;
function check(label, passed) {
  console.log(`${passed ? "PASS" : "FAIL"} ${label}`);
  if (!passed) ok = false;
}

installH();
// TSX component importing a TSX component and an HTML component
const badge = await import(pathToFileURL(path.join(root, "out/badge-card.js")).href);
const badgeHtml = renderNode(badge.BadgeCard.render({
  props: { title: "Novo produto" },
  state: badge.BadgeCard.state.initial,
}));
check("TSX BadgeCard imports TSX TypeTag child", badgeHtml.includes('<span class="type-tag">Novo</span>'));
check("TSX BadgeCard imports HTML Rule child via js_view_codegen", badgeHtml.includes('<hr class="rule rule--focus">'));
check("TSX BadgeCard renders its own markup", badgeHtml.includes('<article class="badge-card">'));

// TSX island adapter built from the same component (used by the HTML page)
const island = await import(pathToFileURL(path.join(root, "out/islands/counter-card.island.js")).href);
const props = { label: "Características", tone: "focus" };
let [model] = island.init(props);
let islandHtml = renderNode(island.view(model, props));
check("island init/view renders props into TSX markup", islandHtml.includes("Características") && islandHtml.includes('data-tone="focus"'));
check("island view renders initial idle state", islandHtml.includes('class="counter-card"') && islandHtml.includes(">0<"));
[model] = island.update({ type: "increment" }, model);
islandHtml = renderNode(island.view(model, props));
check("island update increment transitions state", islandHtml.includes('class="counter-card counter-card--active"') && islandHtml.includes(">1<"));
[model] = island.update({ type: "reset" }, model);
check("island update reset returns to idle", model.kind === "idle");

// HTML parent imported the TSX component via <link> and rendered it with props/island stamp
const rendered = fs.readFileSync(parentRenderedPath, "utf8");
check("parent HTML resolved the TSX link at compile time", rendered.includes('class="parent-shell"'));
check("TSX component is stamped as an island", rendered.includes('data-insular-island="tree"'));
check("island props were passed through from HTML", rendered.includes("data-insular-props=") && rendered.includes("Características") && rendered.includes("focus"));
check("HTML server render contains generated TSX markup", rendered.includes('class="counter-card"') && rendered.includes('data-tone="focus"'));
check("HTML server render keeps TSX salt binding", rendered.includes("data-insular-salt-click="));
if (!ok) process.exit(1);
