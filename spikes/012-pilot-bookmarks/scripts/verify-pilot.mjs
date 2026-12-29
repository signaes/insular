import fs from "node:fs";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { installH, renderNode } from "./h.mjs";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
let ok = true;
function check(label, passed) {
  console.log(`${passed ? "PASS" : "FAIL"} ${label}`);
  if (!passed) ok = false;
}
const manifest = JSON.parse(fs.readFileSync(path.join(root, "out/manifest.json"), "utf8"));
const page = fs.readFileSync(path.join(root, "out/index.html"), "utf8");
check("page links hashed island script", page.includes(manifest.assets[0].file));
check("island asset exists and matches hash", fs.existsSync(path.join(root, "out", manifest.assets[0].file)) && manifest.assets[0].sha256.length === 64);
check("static page carries initial component markup", page.includes('class="bookmark-app"') && page.includes("Meus favoritos") && page.includes("Figma"));
check("static page has props JSON and mount point", page.includes('id="bookmark-props"') && page.includes("data-bookmark-manager"));
check("bundle size metrics captured", manifest.metrics.islandBytes > 0 && manifest.metrics.baselineBytes > 0);

installH();
const mod = await import(pathToFileURL(path.join(root, "out/bookmark-manager.js")).href);
const component = mod.BookmarkManager;
const props = JSON.parse(fs.readFileSync(path.join(root, "fixtures/default.json"), "utf8"));
const render = (state) => renderNode(component.render({ props, state }));
function ev(dataset = {}, value = "") {
  return { currentTarget: { dataset }, target: { value } };
}
const initial = component.state.initial;
const initialHtml = render(initial);
check("initial render shows selected tag bookmarks", initialHtml.includes('data-bookmark="b1"') && initialHtml.includes('data-bookmark="b4"') && !initialHtml.includes('data-bookmark="b2"'));

let s = component.transitions.toggleTag({ state: initial, props, event: ev({ tag: "dev" }) });
check("toggleTag opens another tag", s.openTags.includes("dev") && render(s).includes("MDN Web Docs"));
s = component.transitions.selectTag({ state: s, props, event: ev({ tag: "dev" }) });
check("selectTag filters the list", s.selectedTag === "dev" && render(s).includes('data-bookmark="b2"') && !render(s).includes('data-bookmark="b1"'));

s = component.transitions.startEdit({ state: initial, props, event: ev({ id: "b1" }) });
check("startEdit enters editing with draft props", s.kind === "editing" && s.editingId === "b1" && s.draftLabel === "Figma");
s = component.transitions.editUrl({ state: s, props, event: ev({}, "not-a-url") });
s = component.transitions.saveEdit({ state: s, props, event: ev() });
check("saveEdit validates URL and stays editing with error", s.kind === "editing" && typeof s.error === "string" && s.error.includes("URL"));
check("validation error is rendered", render(s).includes('role="alert"'));
s = component.transitions.editLabel({ state: s, props, event: ev({}, "Figma Design") });
s = component.transitions.editUrl({ state: s, props, event: ev({}, "https://figma.com/design") });
s = component.transitions.saveEdit({ state: s, props, event: ev() });
check("valid save returns to idle and updates bookmark", s.kind === "idle" && s.saved.b1.label === "Figma Design" && s.saved.b1.url === "https://figma.com/design");
const savedHtml = render(s);
check("edited bookmark rendered in place", savedHtml.includes("Figma Design") && savedHtml.includes("https://figma.com/design"));

s = component.transitions.requestDelete({ state: s, props, event: ev({ id: "b1" }) });
check("requestDelete opens confirmation modal", s.kind === "deleting" && render(s).includes("Remover favorito?"));
s = component.transitions.cancelDelete({ state: s, props, event: ev() });
check("cancelDelete closes modal without deleting", s.kind === "idle" && render(s).includes('data-bookmark="b1"'));
s = component.transitions.confirmDelete({ state: component.transitions.requestDelete({ state: s, props, event: ev({ id: "b1" }) }), props, event: ev() });
check("confirmDelete removes bookmark from render", s.kind === "idle" && s.deleted.includes("b1") && !render(s).includes('data-bookmark="b1"'));

const variantCells = component.state.variants.length;
check("state variants declared for review matrix", variantCells === 4);
if (!ok) process.exit(1);
