// Host-side runtime adapter: chooses Node or Deno, spawns runner.mjs, validates and diffs output.
import { spawnSync } from "node:child_process";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";

const here = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(here, "..");
const host =
  typeof Deno !== "undefined"
    ? { name: "deno", version: Deno.version.deno }
    : { name: "node", version: process.version };

function runCommand(command, args) {
  if (typeof Deno !== "undefined") {
    const output = new Deno.Command(command, {
      args,
      stdout: "piped",
      stderr: "piped",
    }).outputSync();
    const decoder = new TextDecoder();
    return {
      status: output.code,
      stdout: decoder.decode(output.stdout),
      stderr: decoder.decode(output.stderr),
    };
  }
  const result = spawnSync(command, args, { encoding: "utf8" });
  return { status: result.status ?? 1, stdout: result.stdout ?? "", stderr: result.stderr ?? "" };
}

function parseArgs(argv) {
  const args = { runtime: process.env.INSULAR_JS_RUNTIME || "auto", job: "jobs/status-row.json", out: "out" };
  for (let i = 0; i < argv.length; i += 2) {
    const key = argv[i].replace(/^--/, "");
    args[key] = argv[i + 1];
  }
  return args;
}

function runtimes() {
  const list = [];
  const node = runCommand("node", ["--version"]);
  if (node.status === 0) list.push({ name: "node", version: node.stdout.trim(), command: "node" });
  const denoCandidates = [process.env.DENO_BIN, path.join(os.homedir(), ".deno/bin/deno"), "deno"].filter(Boolean);
  for (const candidate of denoCandidates) {
    const probe = runCommand(candidate, ["--version"]);
    if (probe.status === 0) {
      const version = (probe.stdout.match(/deno\s+(\S+)/) || [])[1] || probe.stdout.trim();
      list.push({ name: "deno", version, command: candidate, extraArgs: ["run", "--allow-read", "--allow-write"] });
      break;
    }
  }
  return list;
}

function selectRuntime(requested) {
  const available = runtimes();
  if (requested === "auto") {
    const preferred = available.find((r) => r.name === "node") || available[0];
    if (!preferred) throw new Error("no JS runtime available (need node or deno)");
    return [preferred];
  }
  if (requested === "both") {
    for (const name of ["node", "deno"]) {
      if (!available.some((r) => r.name === name)) throw new Error(`runtime ${name} is not available`);
    }
    return available.filter((r) => ["node", "deno"].includes(r.name));
  }
  const found = available.find((r) => r.name === requested);
  if (!found) throw new Error(`requested runtime ${requested} is not available`);
  return [found];
}

function findDenoConfig(startDir) {
  let dir = path.resolve(startDir);
  for (;;) {
    const candidate = path.join(dir, "deno.json");
    if (fs.existsSync(candidate)) return candidate;
    const parent = path.dirname(dir);
    if (parent === dir) return null;
    dir = parent;
  }
}

function runOne(rt, jobPath) {
  const runner = path.join(here, "runner.mjs");
  const args = [...(rt.extraArgs || [])];
  if (rt.name === "deno") {
    const config = findDenoConfig(path.dirname(jobPath));
    if (config) args.push("--config", config);
  }
  args.push(runner, jobPath);
  const result = runCommand(rt.command, args);
  if (result.status !== 0) {
    throw new Error(`${rt.name} runner failed (${result.status}): ${result.stderr || result.stdout}`);
  }
  const parsed = JSON.parse(result.stdout);
  if (parsed.runtime.name !== rt.name) {
    throw new Error(`runner reported ${parsed.runtime.name} but adapter selected ${rt.name}`);
  }
  parsed.adapter = { runtime: rt.name, version: rt.version, host };
  return parsed;
}

const args = parseArgs(process.argv.slice(2));
const jobPath = path.resolve(root, args.job);
const outDir = path.resolve(root, args.out);
fs.mkdirSync(outDir, { recursive: true });

const selected = selectRuntime(args.runtime);
const results = selected.map((rt) => {
  const result = runOne(rt, jobPath);
  fs.writeFileSync(path.join(outDir, `result-${rt.name}.json`), JSON.stringify(result, null, 2) + "\n");
  const cellsDir = path.join(outDir, `cells-${rt.name}`);
  fs.mkdirSync(cellsDir, { recursive: true });
  for (const cell of result.cells) {
    fs.writeFileSync(path.join(cellsDir, `${cell.name}.html`), cell.html + "\n");
  }
  console.log(`PASS [${rt.name} ${rt.version} via ${host.name}] rendered ${result.cells.length} cells`);
  return result;
});

let ok = true;
for (const result of results) {
  if (!result.transitionClosure) {
    console.log(`FAIL [${result.runtime.name}] transition closure`);
    ok = false;
  }
  if (result.name !== "sidebar-tree-item" || result.variants !== 4) {
    console.log(`FAIL [${result.runtime.name}] descriptor metadata`);
    ok = false;
  }
  if (result.toggleCore !== result.toggleReference) {
    console.log(`FAIL [${result.runtime.name}] toggle initial->expanded mismatch`);
    ok = false;
  }
  for (const cell of result.cells) {
    if (cell.core !== cell.reference) {
      console.log(`FAIL [${result.runtime.name}] cell ${cell.name} differs from reference`);
      ok = false;
    }
  }
}
if (results.length > 1) {
  const [first, second] = results;
  const same =
    JSON.stringify(first.cells.map((c) => c.html)) === JSON.stringify(second.cells.map((c) => c.html)) &&
    first.toggleCore === second.toggleCore &&
    JSON.stringify(first.transitions) === JSON.stringify(second.transitions);
  console.log(`${same ? "PASS" : "FAIL"} node and deno produced byte-identical cells, toggle output and metadata`);
  if (!same) ok = false;
}
if (!ok) process.exit(1);
console.log(`PASS runtime adapter (${args.runtime}) finished`);
