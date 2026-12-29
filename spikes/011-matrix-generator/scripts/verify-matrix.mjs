import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const outDir = path.resolve(root, process.argv[2] || "out/node");
const matrix = JSON.parse(fs.readFileSync(path.join(outDir, "matrix.json"), "utf8"));
let ok = true;
function check(label, passed) {
  console.log(`${passed ? "PASS" : "FAIL"} ${label}`);
  if (!passed) ok = false;
}
const byName = Object.fromEntries(matrix.components.map((c) => [c.name, c]));
check("matrix has both components", matrix.components.length === 2 && byName["counter-card"] && byName["price-tag"]);
const counter = byName["counter-card"];
check("counter-card cells cover fixtures x variants", counter.cells.length === 2 * 3);
check("counter-card cell files exist", counter.cells.every((cell) => fs.existsSync(path.join(outDir, cell.file))));
const idleCell = counter.cells.find((c) => c.fixture === "default" && c.label === "default__kind-idle");
check("idle cell rendered real content", idleCell && fs.readFileSync(path.join(outDir, idleCell.file), "utf8").includes('class="counter-card"'));
const reset = counter.transitions.find((t) => t.fixture === "default" && t.from === "kind-idle" && t.transition === "reset");
check("reset transition links to the idle cell", reset && reset.to && reset.to.endsWith("kind-idle.html"));
const increment = counter.transitions.find((t) => t.fixture === "default" && t.from === "kind-idle" && t.transition === "increment");
check("off-matrix increment state recorded explicitly", increment && increment.outcome === "state" && (increment.to === null || increment.to.endsWith(".html")));
check("price-tag has one state x two fixtures", byName["price-tag"].cells.length === 2);
const gallery = fs.readFileSync(path.join(outDir, "index.html"), "utf8");
check("gallery links every cell", matrix.components.every((c) => c.cells.every((cell) => gallery.includes(cell.file))));
check("all cells report a11y ok", matrix.components.every((c) => c.cells.every((cell) => cell.a11y === "ok")));
if (!ok) process.exit(1);
