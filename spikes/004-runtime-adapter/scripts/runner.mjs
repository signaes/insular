// Build-time component runner. Works under Node or Deno: it only reads a job JSON,
// imports the lowered ESM component, and prints a JSON result on stdout.
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { installH, renderNode, normalizeCore } from "./h.mjs";

const runtime =
  typeof Deno !== "undefined"
    ? { name: "deno", version: Deno.version.deno }
    : { name: "node", version: process.version };

const jobPath = process.argv[2];
if (!jobPath) {
  console.error("usage: runner.mjs <job.json>");
  process.exit(2);
}
const job = JSON.parse(fs.readFileSync(jobPath, "utf8"));
const jobDir = path.dirname(path.resolve(jobPath));
const moduleUrl = pathToFileURL(path.resolve(jobDir, job.module)).href;

installH();
const mod = await import(moduleUrl);
const component = mod[job.export];

const referenceDir = path.resolve(jobDir, job.referenceDir);
function referenceCore(file) {
  return normalizeCore(fs.readFileSync(path.join(referenceDir, file), "utf8"));
}

const cells = [];
for (const fixture of job.fixtures) {
  for (const stateSpec of job.states) {
    const props = { ...(job.baseProps || {}), ...fixture.props };
    const html = renderNode(component.render({ props, state: stateSpec.state }));
    const referenceFile = `${fixture.name}__${stateSpec.referenceSuffix ?? stateSpec.name}.snapshot.html`;
    cells.push({
      name: `${fixture.name}--${stateSpec.name}`,
      referenceFile,
      html,
      core: normalizeCore(html),
      reference: referenceCore(referenceFile),
    });
  }
}

function validState(state) {
  if (state && state.kind === "collapsed") return true;
  if (state && state.kind === "expanded") {
    return state.focusedLeaf === null || (Number.isInteger(state.focusedLeaf) && state.focusedLeaf >= 0);
  }
  return false;
}
const fakeEvent = { currentTarget: { dataset: { index: "1" } } };
const transitions = {};
for (const state of component.state.variants) {
  for (const [name, transition] of Object.entries(component.transitions)) {
    const result = transition({ state, props: job.baseProps || {}, event: fakeEvent });
    const key = `${JSON.stringify(state)}::${name}`;
    transitions[key] = validState(result) || Boolean(result && result.bridge && result.bridge.target === job.bridgeTarget);
  }
}
const initial = component.state.initial;
const firstFixture = job.fixtures[0];
const toggled = component.transitions[job.toggleTransition]({
  state: initial,
  props: { ...(job.baseProps || {}), ...firstFixture.props },
  event: fakeEvent,
});
const toggledHtml = renderNode(component.render({ props: { ...(job.baseProps || {}), ...firstFixture.props }, state: toggled }));

const output = {
  runtime,
  name: component.name,
  variants: component.state.variants.length,
  transitions: Object.keys(component.transitions).sort(),
  cells,
  transitionClosure: Object.values(transitions).every(Boolean),
  toggleCore: normalizeCore(toggledHtml),
  toggleReference: referenceCore(job.toggleReference),
};
process.stdout.write(JSON.stringify(output, null, 2) + "\n");
