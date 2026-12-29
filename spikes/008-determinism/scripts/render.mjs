import path from "node:path";
import { pathToFileURL } from "node:url";
import { installH, renderNode } from "./h.mjs";

const componentPath = process.argv[2];
if (!componentPath) {
  console.error("usage: render.mjs <component.js>");
  process.exit(2);
}
installH();
const mod = await import(pathToFileURL(path.resolve(componentPath)).href);
const component = mod.PriceTag ?? mod.default;
const props = { label: "Suporte Básico", amountCents: 6900, formattedWhen: "2026-12-29" };
process.stdout.write(renderNode(component.render({ props, state: component.state.initial })) + "\n");
