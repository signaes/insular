import fs from "node:fs";
import { extractTemplateProps, literalValues } from "./props-lib.mjs";

const [metadataPath, templatePath, tagName] = process.argv.slice(2);
const metadata = JSON.parse(fs.readFileSync(metadataPath, "utf8"));
const html = fs.readFileSync(templatePath, "utf8");
const usages = extractTemplateProps(html, tagName);
if (usages.length === 0) {
  console.error(`${templatePath}: no <${tagName}> usages found`);
  process.exit(1);
}
const props = metadata.props;
const known = new Map(props.map((prop) => [prop.name, prop]));
const errors = [];
for (const [index, usage] of usages.entries()) {
  const label = `${templatePath} <${tagName}>#${index + 1}`;
  for (const prop of props) {
    if (!prop.optional && !(prop.name in usage.values)) {
      errors.push(`${label}: missing required prop \`${prop.name}\` (${prop.type})`);
    }
  }
  for (const [name, raw] of Object.entries(usage.values)) {
    const prop = known.get(name);
    if (!prop) {
      errors.push(`${label}: unknown prop \`${name}\``);
      continue;
    }
    if (prop.type === "string" && raw === "") {
      errors.push(`${label}: prop \`${name}\` must not be empty`);
    }
    const allowed = literalValues(prop.type);
    if (allowed && usage.literalKinds[name] && !allowed.includes(raw)) {
      errors.push(`${label}: prop \`${name}\` must be one of ${allowed.join(", ")}; got ${JSON.stringify(raw)}`);
    }
  }
}
if (errors.length) {
  console.error(errors.join("\n"));
  process.exit(1);
}
console.log(`PASS template ${templatePath} uses <${tagName}> with declared props`);
