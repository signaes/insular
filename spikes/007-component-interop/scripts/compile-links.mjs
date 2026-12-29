// Build-time linker: compiles <link rel="insular-import"> targets ending in .tsx
// (literal relative hrefs and {{ components('...') }} helper hrefs) into generated
// Insular HTML component templates, then rewrites the link.
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { installH, renderNode } from "./h.mjs";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const pagePath = path.join(root, "pages/parent.html");
const componentsRoot = path.join(root, "components");
const outDir = path.join(root, "out/linked");
fs.rmSync(outDir, { recursive: true, force: true });
fs.mkdirSync(path.join(outDir, "components"), { recursive: true });
fs.mkdirSync(path.join(root, "out/islands"), { recursive: true });

const linkPattern = /<link\s+rel="insular-import"\s+href="([^"]+)"\s*>/g;
const helperPattern = /^\{\{\s*components\(\s*['"]([^'"]+)['"]\s*\)\s*\}\}$/;
let page = fs.readFileSync(pagePath, "utf8");
const links = [...page.matchAll(linkPattern)].map((m) => m[1]);
const tsxLinks = links.filter((href) => {
  if (href.endsWith(".tsx")) return true;
  const match = href.match(helperPattern);
  return Boolean(match && match[1].endsWith(".tsx"));
});
if (tsxLinks.length === 0) throw new Error("no .tsx component links found in parent page");

installH();
for (const href of tsxLinks) {
  const helperMatch = href.match(helperPattern);
  const sourcePath = helperMatch
    ? path.join(componentsRoot, helperMatch[1])
    : path.resolve(path.dirname(pagePath), href);
  if (!fs.existsSync(sourcePath)) throw new Error(`imported component not found: ${sourcePath}`);
  const source = fs.readFileSync(sourcePath, "utf8");
  const stem = path.basename(sourcePath, ".tsx");
  const loweredPath = path.join(root, "out", `${stem}.js`);
  if (!fs.existsSync(loweredPath)) throw new Error(`lowered component missing: ${loweredPath}`);
  const mod = await import(pathToFileURL(loweredPath).href);
  const exportMatch = source.match(/export const (\w+) = defineComponent/);
  if (!exportMatch) throw new Error(`no exported component in ${sourcePath}`);
  const component = mod[exportMatch[1]];
  if (!component) throw new Error(`export ${exportMatch[1]} missing from ${loweredPath}`);

  const propsBlock = source.match(/export type Props\s*=\s*\{([\s\S]*?)\};/);
  const propNames = propsBlock
    ? [...propsBlock[1].matchAll(/\b(\w+)\??\s*:/g)].map((m) => m[1])
    : [];
  const sentinelProps = Object.fromEntries(propNames.map((name) => [name, `{{ ${name} }}`]));
  const initialHtml = renderNode(component.render({ props: sentinelProps, state: component.state.initial }));

  const generatedPath = helperMatch
    ? path.join(outDir, "components", `${stem}.html`)
    : path.join(outDir, `${stem}.html`);
  fs.writeFileSync(generatedPath, initialHtml + "\n");
  const rewrite = helperMatch ? `{{ components('${stem}.html') }}` : `./${stem}.html`;
  page = page.replace(`href="${href}"`, `href="${rewrite}"`);

  const islandModule = `// Generated island adapter for TSX component ${stem}.
import { ${exportMatch[1]} as Component } from "../${stem}.js";

export const init = (props) => [Component.state.initial, []];

export const update = (msg, model) => {
  const name = msg && (msg.type || msg.action || msg.name);
  const transition = name ? Component.transitions[name] : undefined;
  if (!transition) return [model, []];
  const result = transition({ state: model, props: {}, event: { currentTarget: { dataset: msg.dataset || {} } } });
  return [result && result.kind ? result : model, []];
};

export const view = (model, props) => Component.render({ props, state: model });
`;
  fs.writeFileSync(path.join(root, "out/islands", `${stem}.island.js`), islandModule);
  console.log(`linked ${href} -> ${rewrite} (${path.relative(outDir, generatedPath)}, props ${propNames.join(", ")})`);
}
fs.writeFileSync(path.join(outDir, "parent.html"), page);
