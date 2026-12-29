// Static props x state matrix generator built on the spike 010 component manifest.
import crypto from "node:crypto";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { installH, renderNode } from "./h.mjs";

const here = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(here, "..");
const args = Object.fromEntries(
  process.argv.slice(2).reduce((pairs, item, index, list) => {
    if (item.startsWith("--")) pairs.push([item.slice(2), list[index + 1]]);
    return pairs;
  }, []),
);
const modelDir = path.resolve(root, args.model || "../010-component-model");
const outDir = path.resolve(root, args.out || "out");

function stateLabel(state) {
  return Object.keys(state)
    .sort()
    .map((key) => `${key}-${state[key] === null ? "null" : state[key]}`)
    .join("_")
    .replace(/[^a-zA-Z0-9_-]+/g, "-");
}

function stateKey(state) {
  return JSON.stringify(Object.keys(state).sort().map((key) => [key, state[key]]));
}

function slug(value) {
  return String(value).toLowerCase().replace(/[^a-z0-9]+/g, "-").replace(/^-|-$/g, "") || "x";
}

function page(body, title) {
  return `<!doctype html>
<html lang="pt-BR">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>${title}</title>
<style>
body { font-family: system-ui, sans-serif; margin: 2rem; background: #faf9f7; color: #222; }
main { background: white; border: 1px solid #ddd; border-radius: 0.5rem; padding: 1.5rem; max-width: 36rem; }
a { color: #14532d; }
</style>
</head>
<body>
${body}
</body>
</html>
`;
}

function a11yIssues(markup) {
  const issues = [];
  const buttons = [...markup.matchAll(/<button\b[^>]*>([\s\S]*?)<\/button>/g)];
  for (const [whole, inner] of buttons) {
    const text = inner.replace(/<[^>]+>/g, "").trim();
    if (!text && !/aria-label=/.test(whole)) issues.push("button without accessible text");
  }
  for (const img of markup.match(/<img\b[^>]*>/g) || []) {
    if (!/\balt=/.test(img)) issues.push("img without alt");
  }
  if (/\btabindex=["']?[1-9]/.test(markup)) issues.push("positive tabindex");
  return [...new Set(issues)];
}

const manifest = JSON.parse(fs.readFileSync(path.join(modelDir, "out/components.json"), "utf8"));
fs.rmSync(outDir, { recursive: true, force: true });
fs.mkdirSync(outDir, { recursive: true });
installH();

const matrix = { schemaVersion: 1, generator: "insular-matrix-prototype", components: [] };
for (const component of manifest.components) {
  const stem = path.basename(component.source, path.extname(component.source));
  const mod = await import(pathToFileURL(path.join(modelDir, "out", `${stem}.js`)).href);
  const descriptor = mod[component.export];
  const fixtures = JSON.parse(fs.readFileSync(path.join(modelDir, component.fixtures.file), "utf8"));
  const compDir = path.join(outDir, "matrix", component.name);
  fs.mkdirSync(compDir, { recursive: true });
  const cells = [];
  const cellByState = new Map();
  const variants = descriptor.state.variants;
  for (const [fixtureName, fixtureProps] of Object.entries(fixtures)) {
    for (const [index, state] of variants.entries()) {
      const label = `${slug(fixtureName)}__${stateLabel(state)}`;
      const file = `matrix/${component.name}/${label}.html`;
      const markup = renderNode(descriptor.render({ props: fixtureProps, state }));
      const a11y = a11yIssues(markup);
      if (a11y.length) throw new Error(`${component.name} ${label} a11y issues: ${a11y.join("; ")}`);
      const html = page(
        `<main data-component="${component.name}" data-fixture="${fixtureName}" data-state="${label}">\n${markup}\n</main>\n<p><a href="../../index.html#${component.name}">Voltar à galeria</a></p>`,
        `${component.name} · ${fixtureName} · ${label}`,
      );
      fs.writeFileSync(path.join(outDir, file), html);
      const cell = {
        fixture: fixtureName,
        stateIndex: index,
        state,
        label,
        file,
        sha256: crypto.createHash("sha256").update(html).digest("hex"),
        a11y: "ok",
      };
      cells.push(cell);
      cellByState.set(`${fixtureName}::${stateKey(state)}`, file);
    }
  }
  const transitions = [];
  const fakeEvent = { currentTarget: { dataset: { index: "1", value: "" } } };
  for (const [fixtureName, fixtureProps] of Object.entries(fixtures)) {
    for (const [index, state] of variants.entries()) {
      for (const [name, transition] of Object.entries(descriptor.transitions)) {
        let result;
        try {
          result = transition({ state, props: fixtureProps, event: fakeEvent });
        } catch (error) {
          throw new Error(`${component.name} transition ${name} threw: ${error.message}`);
        }
        const isBridge = result && typeof result === "object" && "bridge" in result;
        const target = !isBridge && result && cellByState.get(`${fixtureName}::${stateKey(result)}`);
        transitions.push({
          fixture: fixtureName,
          from: stateLabel(state),
          transition: name,
          outcome: isBridge ? "bridge" : "state",
          to: target || null,
          result: isBridge ? result.bridge : result,
        });
      }
    }
  }
  if (cells.length !== Object.keys(fixtures).length * variants.length) {
    throw new Error(`${component.name} cell count mismatch`);
  }
  matrix.components.push({
    name: component.name,
    variants: variants.length,
    fixtures: Object.keys(fixtures).length,
    cells,
    transitions,
  });
}

const galleryRows = matrix.components
  .map((component) => {
    const links = component.cells
      .map((cell) => `<li><a href="./${cell.file}">${cell.fixture} · ${cell.label}</a> <code>${cell.sha256.slice(0, 12)}</code></li>`)
      .join("\n");
    return `<section id="${component.name}"><h2>${component.name}</h2><ul>\n${links}\n</ul></section>`;
  })
  .join("\n");
fs.writeFileSync(
  path.join(outDir, "index.html"),
  page(`<h1>Props × state matrix</h1>\n${galleryRows}`, "Props × state matrix"),
);
fs.writeFileSync(path.join(outDir, "matrix.json"), JSON.stringify(matrix, null, 2) + "\n");
console.log(`generated ${matrix.components.length} components -> ${outDir}`);
