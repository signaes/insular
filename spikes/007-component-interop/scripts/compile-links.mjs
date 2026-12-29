// Build-time linker: compiles <link rel="insular-import" href="...tsx"> targets into
// generated Insular HTML component templates and rewrites the page link.
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { installH, renderNode } from "./h.mjs";

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "..");
const pagePath = path.join(root, "pages/parent.html");
const outDir = path.join(root, "out/linked");
fs.rmSync(outDir, { recursive: true, force: true });
fs.mkdirSync(outDir, { recursive: true });
fs.mkdirSync(path.join(root, "out/islands"), { recursive: true });

const linkPattern = /<link\s+rel="insular-import"\s+href="([^"]+)"\s*>/g;
let page = fs.readFileSync(pagePath, "utf8");
const tsxLinks = [...page.matchAll(linkPattern)].map((m) => m[1]).filter((href) => href.endsWith(".tsx"));
if (tsxLinks.length === 0) throw new Error("no .tsx component links found in parent page");

installH();
for (const href of tsxLinks) {
  const sourcePath = path.resolve(path.dirname(pagePath), href);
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
  const generatedName = `${stem}.html`;
  fs.writeFileSync(path.join(outDir, generatedName), initialHtml + "\n");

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

  page = page.replace(href, `./${generatedName}`);
  console.log(`linked ${href} -> ./${generatedName} (server template with props ${propNames.join(", ")})`);
}
fs.writeFileSync(path.join(outDir, "parent.html"), page);
