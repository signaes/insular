import crypto from "node:crypto";
import fs from "node:fs";
import path from "node:path";
import vm from "node:vm";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const manifest = JSON.parse(fs.readFileSync(path.join(root, "out/manifest.json"), "utf8"));
const entryPath = path.join(root, "out", manifest.entry);
const code = fs.readFileSync(entryPath, "utf8");
const entry = manifest.files.find((f) => f.file === manifest.entry);
let ok = true;
function check(label, passed) {
  console.log(`${passed ? "PASS" : "FAIL"} ${label}`);
  if (!passed) ok = false;
}
check("manifest entry exists", fs.existsSync(entryPath));
check("manifest hash matches content", crypto.createHash("sha256").update(code).digest("hex") === entry.sha256);
check("manifest filename embeds hash prefix", path.basename(entryPath).includes(entry.sha256.slice(0, 16)));
check("tree-shaken unused export absent from bundle", !code.includes("TREE_SHAKE_ME_SHOULD_NOT_BE_BUNDLED"));
const sandbox = { globalThis: {} };
vm.createContext(sandbox);
vm.runInContext(code, sandbox);
const island = sandbox.InsularIsland;
check("bundle exposes InsularIsland global", Boolean(island));
check("clsx classes preserved", island.toggleClasses(true).className === "sidebar-tree-item sidebar-tree-item--open");
check("closed class toggles", island.toggleClasses(false).className === "sidebar-tree-item sidebar-tree-item--closed");
check("aria-expanded stringified", island.toggleClasses(true)["aria-expanded"] === "true");
check("focused leaf class", island.focusClass(2, 2) === "sidebar-tree-leaf-link sidebar-tree-leaf-link--focus");
check("price format", island.priceLabel(6900) === "R$ 69,00");
check("size within budget (< 5 KB)", Buffer.byteLength(code) < 5000);
if (!ok) process.exit(1);
