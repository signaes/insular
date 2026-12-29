import fs from "node:fs";

const files = process.argv.slice(2);
if (files.length < 2) {
  console.error("usage: stability.mjs <a> <b> [...]");
  process.exit(2);
}
const contents = files.map((file) => fs.readFileSync(file, "utf8"));
const same = contents.every((content) => content === contents[0]);
if (!same) {
  console.error("snapshot instability detected across:", files.join(", "));
  process.exit(1);
}
console.log(`PASS stable snapshot across ${files.length} renders: ${contents[0].trim()}`);
