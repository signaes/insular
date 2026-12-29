// Build the standalone bookmark/tag manager pilot: lower TSX, generate static page, bundle island.
import { execFileSync } from "node:child_process";
import crypto from "node:crypto";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { rolldown } from "rolldown";
import { installH, renderNode } from "./h.mjs";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const targetDir = process.env.CARGO_TARGET_DIR || path.join(root, "target");
const lowerer = path.join(targetDir, "debug/spike-oxc-lower");
const tsrs = process.env.TSRS_BIN || "tsrs";

function run(command, args, label, optional = false) {
  try {
    execFileSync(command, args, { cwd: root, encoding: "utf8", stdio: "pipe" });
    console.log(`PASS ${label}`);
  } catch (error) {
    if (optional) {
      console.log(`SKIP ${label}`);
      return false;
    }
    console.error(`FAIL ${label}`);
    if (error.stdout) console.error(String(error.stdout));
    if (error.stderr) console.error(String(error.stderr));
    process.exit(1);
  }
  return true;
}

const outDir = path.join(root, "out");
fs.rmSync(outDir, { recursive: true, force: true });
fs.mkdirSync(path.join(outDir, "assets"), { recursive: true });
run(lowerer, ["out", "components/runtime.ts", "components/bookmark-manager.tsx"], "oxc lowered BookmarkManager");
run(lowerer, ["--check-imports", "components/bookmark-manager.tsx"], "import boundary passed");
run(lowerer, ["--check-purity", "components/bookmark-manager.tsx"], "purity check passed");
run(lowerer, ["--lint-components", "components/bookmark-manager.tsx"], "component lint passed");
run(tsrs, ["-p", "."], "tsrs type check passed", true);

fs.copyFileSync(path.join(root, "styles/app.css"), path.join(outDir, "styles.css"));
const props = JSON.parse(fs.readFileSync(path.join(root, "fixtures/default.json"), "utf8"));

installH();
const mod = await import(pathToFileURL(path.join(outDir, "bookmark-manager.js")).href);
const component = mod.BookmarkManager;
const initialMarkup = renderNode(component.render({ props, state: component.state.initial }));
if (!initialMarkup.includes("bookmark-app")) throw new Error("initial render failed");

// Bundle the client island with Rolldown (ESM, minified, hashed filename).
const bundle = await rolldown({ input: path.join(root, "client/main.js") });
const { output } = await bundle.generate({
  format: "iife",
  minify: true,
  sourcemap: true,
  entryFileNames: "app-[hash].js",
});
const chunk = output.find((item) => item.type === "chunk");
const map = output.find((item) => item.type === "asset" && item.fileName.endsWith(".map"));
if (!chunk) throw new Error("rolldown produced no island chunk");
const islandCode = chunk.code;
const islandHash = crypto.createHash("sha256").update(islandCode).digest("hex");
const islandFile = `assets/app-${islandHash.slice(0, 16)}.js`;
fs.writeFileSync(path.join(outDir, islandFile), islandCode);
if (map) fs.writeFileSync(path.join(outDir, `${islandFile}.map`), map.source);

// Minify the handwritten baseline for a bundle-size comparison.
const baselineBundle = await rolldown({ input: path.join(root, "baseline/handwritten.js") });
const baselineOutput = await baselineBundle.generate({ format: "iife", minify: true });
const baselineCode = baselineOutput.output.find((item) => item.type === "chunk").code;
const baselineBytes = Buffer.byteLength(baselineCode);

const page = `<!doctype html>
<html lang="pt-BR">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>${props.title}</title>
<link rel="stylesheet" href="./styles.css">
</head>
<body>
<div id="app" data-bookmark-manager>
${initialMarkup}
</div>
<script type="application/json" id="bookmark-props">${JSON.stringify(props).replace(/</g, "\\u003c")}</script>
<script type="module" src="./${islandFile}"></script>
</body>
</html>
`;
fs.writeFileSync(path.join(outDir, "index.html"), page);

const tsxLines = fs.readFileSync(path.join(root, "components/bookmark-manager.tsx"), "utf8").split("\n").length;
const baselineLines = fs.readFileSync(path.join(root, "baseline/handwritten.js"), "utf8").split("\n").length;
const manifest = {
  schemaVersion: 1,
  entry: "index.html",
  assets: [
    { file: islandFile, type: "script", sha256: islandHash, size: Buffer.byteLength(islandCode) },
    ...(map ? [{ file: `${islandFile}.map`, type: "sourcemap", size: Buffer.byteLength(map.source) }] : []),
    { file: "styles.css", type: "style", size: fs.statSync(path.join(outDir, "styles.css")).size },
  ],
  initialMarkupSha256: crypto.createHash("sha256").update(initialMarkup).digest("hex"),
  metrics: {
    islandBytes: Buffer.byteLength(islandCode),
    baselineBytes,
    tsxLines,
    baselineLines,
    componentTransitions: Object.keys(component.transitions).length,
  },
};
fs.writeFileSync(path.join(outDir, "manifest.json"), JSON.stringify(manifest, null, 2) + "\n");
console.log(`PASS built static page with ${component.name} initial markup (${initialMarkup.length} chars)`);
console.log(`PASS bundled island ${islandFile} (${manifest.metrics.islandBytes} bytes) vs baseline (${baselineBytes} bytes minified)`);
console.log(`PASS metrics: ${tsxLines} TSX lines vs ${baselineLines} baseline lines`);
