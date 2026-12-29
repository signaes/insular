import crypto from "node:crypto";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { rolldown } from "rolldown";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");

async function build() {
  const bundle = await rolldown({
    input: path.join(root, "island/entry.ts"),
  });
  const { output } = await bundle.generate({
    format: "iife",
    name: "InsularIsland",
    minify: true,
    sourcemap: true,
    entryFileNames: "insular-island-[hash].js",
  });
  const chunk = output.find((item) => item.type === "chunk");
  const map = output.find((item) => item.type === "asset" && item.fileName.endsWith(".map"));
  return { chunk, map };
}

const { chunk, map } = await build();
if (!chunk) throw new Error("rolldown produced no chunk");
const code = chunk.code;
const sha256 = crypto.createHash("sha256").update(code).digest("hex");
const assetsDir = path.join(root, "out", "assets");
fs.rmSync(path.join(root, "out"), { recursive: true, force: true });
fs.mkdirSync(assetsDir, { recursive: true });
const file = `insular-island-${sha256.slice(0, 16)}.js`;
fs.writeFileSync(path.join(assetsDir, file), code);
if (map) {
  fs.writeFileSync(path.join(assetsDir, `${file}.map`), map.source);
}
const manifest = {
  entry: `assets/${file}`,
  files: [
    { file: `assets/${file}`, size: Buffer.byteLength(code), sha256, type: "script" },
    ...(map
      ? [{ file: `assets/${file}.map`, size: Buffer.byteLength(map.source), type: "sourcemap" }]
      : []),
  ],
  inputs: ["island/entry.ts", "island/helpers.ts"],
  bundler: "rolldown",
};
fs.writeFileSync(path.join(root, "out", "manifest.json"), JSON.stringify(manifest, null, 2) + "\n");
console.log(`bundled ${manifest.entry} (${manifest.files[0].size} bytes)`);
