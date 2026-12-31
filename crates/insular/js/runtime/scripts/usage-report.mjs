#!/usr/bin/env node
// Per-usage runtime footprint report and budgets.
//
// Generated island modules import runtime symbols from direct module files, so
// a page only fetches the dependency closure of the modules its islands use.
// This report measures each supported usage profile and the per-module and
// motion-bundle breakdowns from the built dist files.

import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { dirname, join } from "node:path";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");

const RUNTIME_MODULES = [
  "runtime.js",
  "vdom.js",
  "expr.js",
  "diffpatch.js",
  "island.js",
  "events.js",
  "focus.js",
  "drag.js",
  "component.js",
  "bridge.js",
  "effects.js",
  "channel.js",
];

const MOTION_MODULES = [
  "motion/style.js",
  "motion/state.js",
  "motion/driver.js",
  "motion/spring.js",
  "motion/gesture.js",
  "motion/presence.js",
  "motion/core.js",
];

const USAGES = [
  {
    name: "html-island",
    entries: ["island.js"],
    rawBudget: 27648, // 27 KiB
    gzipBudget: 11264, // 11 KiB
  },
  {
    name: "tsx-island",
    entries: ["component.js", "events.js", "effects.js"],
    rawBudget: 36864, // 36 KiB
    gzipBudget: 14336, // 14 KiB
  },
  {
    name: "full-runtime",
    entries: RUNTIME_MODULES,
    rawBudget: 37888, // 37 KiB
    gzipBudget: 15360, // 15 KiB
  },
];

const bytesCache = new Map();

function bytesFor(file) {
  if (!bytesCache.has(file)) {
    bytesCache.set(file, readFileSync(join(root, "dist", file)));
  }

  return bytesCache.get(file);
}

function measure(file) {
  const buffer = bytesFor(file);
  const gzip = execFileSync("gzip", ["-c", `dist/${file}`], {
    cwd: root,
  }).length;

  return { raw: buffer.length, gzip };
}

function importsOf(file) {
  const source = bytesFor(file).toString("utf8");
  const targets = new Set();

  for (const match of source.matchAll(/from\s*["']\.\/([^"']+)["']/g)) {
    targets.add(match[1]);
  }

  return [...targets];
}

function closure(entries) {
  const seen = new Set();
  const queue = [...entries];

  while (queue.length > 0) {
    const file = queue.shift();

    if (seen.has(file)) {
      continue;
    }

    seen.add(file);

    for (const target of importsOf(file)) {
      queue.push(target);
    }
  }

  return [...seen].sort();
}

function total(files) {
  return files.reduce(
    (sum, file) => {
      const size = measure(file);

      return { raw: sum.raw + size.raw, gzip: sum.gzip + size.gzip };
    },
    { raw: 0, gzip: 0 },
  );
}

function formatSize({ raw, gzip }) {
  return `${raw} bytes raw, ${gzip} bytes gzipped`;
}

function reportModuleTable() {
  console.log("runtime module breakdown:");
  const rows = RUNTIME_MODULES.map((file) => ({ file, ...measure(file) }));
  const width = Math.max(...rows.map((row) => row.file.length));

  for (const row of rows) {
    console.log(
      `  ${row.file.padEnd(width)}  ${String(row.raw).padStart(6)} raw  ${String(row.gzip).padStart(6)} gzip`,
    );
  }
}

function reportUsages() {
  console.log("per-usage runtime footprint:");
  let failed = false;

  for (const usage of USAGES) {
    const files = closure(usage.entries);
    const size = total(files);
    const ok = size.raw <= usage.rawBudget && size.gzip <= usage.gzipBudget;

    console.log(
      `  ${usage.name} (${files.length} modules: ${files.join(", ")}): ${formatSize(size)} [budget ${usage.rawBudget} raw / ${usage.gzipBudget} gzip]`,
    );

    if (!ok) {
      failed = true;
    }
  }

  return failed;
}

function reportMotion() {
  console.log("motion bundle feature footprint:");
  const profiles = [
    [
      "tween",
      [
        "motion/style.js",
        "motion/state.js",
        "motion/driver.js",
        "motion/core.js",
      ],
    ],
    [
      "tween+spring",
      [
        "motion/style.js",
        "motion/state.js",
        "motion/driver.js",
        "motion/spring.js",
        "motion/core.js",
      ],
    ],
    [
      "tween+gesture",
      [
        "motion/style.js",
        "motion/state.js",
        "motion/driver.js",
        "motion/gesture.js",
        "motion/core.js",
      ],
    ],
    [
      "tween+presence",
      [
        "motion/style.js",
        "motion/state.js",
        "motion/driver.js",
        "motion/presence.js",
        "motion/core.js",
      ],
    ],
    ["all-features", MOTION_MODULES],
  ];

  for (const [name, files] of profiles) {
    console.log(`  ${name}: ${formatSize(total(files))}`);
  }
}

const failed = reportUsages();
reportModuleTable();
reportMotion();

if (failed) {
  console.error("error: per-usage runtime footprint exceeds its budget");
  process.exit(1);
}
