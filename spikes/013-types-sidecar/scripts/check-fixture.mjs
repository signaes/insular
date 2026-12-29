import fs from "node:fs";
import { validateValues } from "./props-lib.mjs";

const [metadataPath, fixturePath] = process.argv.slice(2);
const metadata = JSON.parse(fs.readFileSync(metadataPath, "utf8"));
const fixtures = JSON.parse(fs.readFileSync(fixturePath, "utf8"));
const errors = [];
for (const [preset, values] of Object.entries(fixtures)) {
  errors.push(...validateValues(metadata.props, values, `${fixturePath}#${preset}`));
}
if (errors.length) {
  console.error(errors.join("\n"));
  process.exit(1);
}
console.log(`PASS fixture ${fixturePath} matches ${metadata.props.length} declared props`);
