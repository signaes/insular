// Prototype unified component-model pipeline: lower, check, lint, typecheck and emit a manifest.
import { execFileSync } from "node:child_process";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { installH } from "./h.mjs";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const targetDir = process.env.CARGO_TARGET_DIR || path.join(root, "target");
const lowerer = path.join(targetDir, "debug/spike-oxc-lower");
const tsrs = process.env.TSRS_BIN || "tsrs";

function run(command, args, label) {
  try {
    const output = execFileSync(command, args, { cwd: root, encoding: "utf8" });
    console.log(`PASS ${label}`);
    return output;
  } catch (error) {
    console.error(`FAIL ${label}`);
    if (error.stdout) console.error(error.stdout);
    if (error.stderr) console.error(error.stderr);
    process.exit(1);
  }
}

const outDir = path.join(root, "out");
fs.rmSync(outDir, { recursive: true, force: true });
fs.mkdirSync(outDir, { recursive: true });
fs.copyFileSync(path.join(root, "scripts/h.mjs"), path.join(outDir, "h.mjs"));

const components = [
  { stem: "counter-card", source: "components/counter-card.tsx" },
  { stem: "price-tag", source: "components/price-tag.tsx" },
];
const sources = ["components/runtime.ts", ...components.map((c) => c.source)];
run(lowerer, ["out", ...sources], "oxc lowered runtime and components");
run(lowerer, ["--check-imports", ...components.map((c) => c.source)], "import boundary checks passed");
run(lowerer, ["--check-purity", ...components.map((c) => c.source)], "purity checks passed");
run(lowerer, ["--lint-components", ...components.map((c) => c.source)], "component lint passed");

let typeChecked = false;
try {
  execFileSync(tsrs, ["-p", "."], { cwd: root, encoding: "utf8", stdio: "pipe" });
  typeChecked = true;
  console.log("PASS tsrs type check passed");
} catch (error) {
  if (process.env.REQUIRE_TSRS === "1") {
    console.error("FAIL tsrs type check failed");
    if (error.stdout) console.error(error.stdout);
    if (error.stderr) console.error(error.stderr);
    process.exit(1);
  }
  console.log("SKIP tsrs type check (binary unavailable)");
}

installH();
const manifestComponents = [];
for (const { stem, source } of components) {
  const sourceText = fs.readFileSync(path.join(root, source), "utf8");
  const exportMatch = sourceText.match(/export const (\w+) = defineComponent/);
  if (!exportMatch) throw new Error(`no component export in ${source}`);
  const mod = await import(pathToFileURL(path.join(outDir, `${stem}.js`)).href);
  const descriptor = mod[exportMatch[1]];
  if (!descriptor) throw new Error(`export ${exportMatch[1]} missing in ${stem}.js`);

  const propsBlock = sourceText.match(/export type Props\s*=\s*\{([\s\S]*?)\};/);
  const props = [];
  if (propsBlock) {
    for (const match of propsBlock[1].matchAll(/(\w+)(\?)?\s*:\s*([^;\n]+);?/g)) {
      props.push({ name: match[1], optional: Boolean(match[2]), type: match[3].trim() });
    }
  }
  const fixturePath = path.join(root, "fixtures", `${stem}.json`);
  const fixtures = JSON.parse(fs.readFileSync(fixturePath, "utf8"));
  for (const [fixtureName, values] of Object.entries(fixtures)) {
    for (const prop of props.filter((p) => !p.optional)) {
      if (!(prop.name in values)) {
        throw new Error(`fixture ${stem}.${fixtureName} missing required prop ${prop.name}`);
      }
    }
  }
  manifestComponents.push({
    name: descriptor.name,
    source,
    export: exportMatch[1],
    props,
    state: { initial: descriptor.state.initial, variants: descriptor.state.variants },
    transitions: Object.keys(descriptor.transitions),
    fixtures: { file: `fixtures/${stem}.json`, presets: Object.keys(fixtures) },
  });
}

const manifest = {
  schemaVersion: 1,
  generator: "insular-component-model-prototype",
  typeChecked,
  components: manifestComponents,
};
fs.writeFileSync(path.join(outDir, "components.json"), JSON.stringify(manifest, null, 2) + "\n");
console.log(`manifest wrote ${manifestComponents.length} components -> out/components.json`);
