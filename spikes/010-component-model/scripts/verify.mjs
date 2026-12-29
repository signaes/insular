import crypto from "node:crypto";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const raw = fs.readFileSync(path.join(root, "out/components.json"), "utf8");
const manifest = JSON.parse(raw);
let ok = true;
function check(label, passed) {
  console.log(`${passed ? "PASS" : "FAIL"} ${label}`);
  if (!passed) ok = false;
}
const byName = Object.fromEntries(manifest.components.map((component) => [component.name, component]));
check("manifest schemaVersion 1", manifest.schemaVersion === 1);
check("manifest contains both components", manifest.components.length === 2 && byName["counter-card"] && byName["price-tag"]);
const counter = byName["counter-card"];
check("counter-card state variants captured", counter.state.variants.length === 3 && counter.state.initial.kind === "idle");
check("counter-card transitions captured", counter.transitions.join(",") === "increment,reset");
check("optional prop schema captured", counter.props.some((p) => p.name === "label" && !p.optional) && counter.props.some((p) => p.name === "tone" && p.optional));
check("fixture presets captured", counter.fixtures.presets.join(",") === "default,empty");
check("price-tag props captured", byName["price-tag"].props.length === 3);
const digest = crypto.createHash("sha256").update(raw).digest("hex");
fs.writeFileSync(path.join(root, "out/manifest.sha256"), digest + "\n");
console.log(`manifest sha256 ${digest}`);
if (!ok) process.exit(1);
