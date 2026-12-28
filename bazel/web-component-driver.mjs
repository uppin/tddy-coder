// The runner of a component test (bazel/web.bzl `tddy_component_tests`): one Cypress process for
// the group's specs, through the module API of the cypress npm package. The test rule
// (`cypress_module_test`) starts this file with the Node of rules_js, sets CYPRESS_RUN_BINARY to
// the Cypress program of the toolchain (MODULE.bazel), and HOME and XDG_CONFIG_HOME to
// TEST_TMPDIR. The spec paths of the group arrive in COMPONENT_SPECS, relative to the package
// directory, which the test starts in (chdir = the package).
//
//   COMPONENT_SPECS="cypress/component/A.cy.tsx cypress/component/B.cy.tsx" \
//   XML_OUTPUT_FILE=/tmp/test.xml web-component-driver.mjs
//
// The run is one JUnit file at XML_OUTPUT_FILE, a suite per spec, and fails when a spec of the
// group did not run, ran zero tests, or Cypress itself failed. Everything the run starts, the
// Xvfb included, is stopped on every exit.

import { spawn } from "node:child_process";
import { createRequire } from "node:module";
import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:net";
import { join } from "node:path";
import { tmpdir } from "node:os";

const started = [];
let scratch = null;
process.on("exit", () => {
  for (const child of started) child.kill();
  if (scratch !== null) rmSync(scratch, { recursive: true, force: true });
});
for (const signal of ["SIGINT", "SIGTERM"]) {
  process.on(signal, () => process.exit(1));
}

// The cypress module, from the package's node_modules in the runfiles tree.
const cypress = createRequire(join(process.cwd(), "package.json"))("cypress");

// Every package runs cypress under the pinned bun (package.json `cypress:component`), and the
// Cypress config of tddy-web imports a TypeScript file by its `.js` name, which bun's resolver
// maps and Node's does not. The test rule starts this file with Node, so the first thing it does
// here is hand itself over to the pinned bun (COMPONENT_BUN) and mirror its exit.
if (typeof Bun === "undefined") {
  const { spawnSync } = await import("node:child_process");
  const { accessSync } = await import("node:fs");
  const { dirname, join } = await import("node:path");
  const { fileURLToPath } = await import("node:url");
  // The path Bazel expanded is relative to the runfiles root. This file sits in the main
  // repository's tree, two directories below it, and in the runfiles tree an external repository
  // sits beside the main one, under its own name and without `external/`.
  const main = dirname(dirname(fileURLToPath(import.meta.url)));
  const runfiles = dirname(main);
  const expanded = process.env.COMPONENT_BUN;
  const bun = [join(runfiles, expanded), join(runfiles, expanded.replace(/^external\//, ""))].find((path) => {
    try {
      accessSync(path);
      return true;
    } catch {
      return false;
    }
  });
  const run = spawnSync(bun, [fileURLToPath(import.meta.url)], { stdio: "inherit" });
  if (run.error) process.stderr.write(`web-component-driver: cannot start ${bun}: ${run.error.message}\n`);
  process.exit(run.status ?? 1);
}

const specs = (process.env.COMPONENT_SPECS ?? "").split(" ").filter((spec) => spec !== "");
if (specs.length === 0) throw new Error("web-component-driver: COMPONENT_SPECS is empty");
if (!process.env.XML_OUTPUT_FILE) throw new Error("web-component-driver: XML_OUTPUT_FILE is not set");

// Everything the run keeps: the Cypress cache, the profiles and the Xvfb socket, below the test's
// own temporary directory, never in the checkout and never in a folder another group shares.
scratch = join(process.env.TEST_TMPDIR ?? tmpdir(), "component-run");
const home = join(scratch, "home");
mkdirSync(join(home, ".config"), { recursive: true });
process.env.HOME = home;
process.env.XDG_CONFIG_HOME = join(home, ".config");
process.env.CYPRESS_CACHE_FOLDER = join(scratch, "cypress-cache");
// The run reports crashes itself; the desktop crash reporter is noise here.
process.env.CYPRESS_CRASH_REPORTS = "0";
// Telemetry is off unless CYPRESS_INTERNAL_ENABLE_TELEMETRY is set; the run leaves it unset.
// The program's update check runs only where the app opens its desktop UI, which it does not here.

if (process.platform === "linux" && !process.env.DISPLAY) {
  // Cypress starts its own Xvfb on display 99 when there is none, and two groups running at once
  // collide on it. Every run starts one here instead, on the display number the kernel hands out.
  const xvfb = spawn("Xvfb", ["-displayfd", "1", "-screen", "0", "1280x1024x24"], { stdio: ["ignore", "pipe", "inherit"] });
  started.push(xvfb);
  const display = await new Promise((resolveDisplay, reject) => {
    let buffer = "";
    xvfb.stdout.on("data", (chunk) => {
      buffer += String(chunk);
      const number = /^(\d+)\s/.exec(buffer + " ");
      if (number) resolveDisplay(number[1]);
    });
    xvfb.on("exit", (code) => reject(new Error(`web-component-driver: Xvfb exited with ${code}`)));
  });
  process.env.DISPLAY = `:${display}`;
}

// The Vite dev server the specs load from: a port this run holds and nobody else has taken.
const port = await new Promise((resolvePort, reject) => {
  const server = createServer();
  server.listen(0, "127.0.0.1", () => {
    const { port: chosen } = server.address();
    server.close(() => resolvePort(chosen));
  });
  server.on("error", reject);
});

const result = await cypress.run({
  testingType: "component",
  spec: specs.join(","),
  config: {
    video: false,
    // The port of the Cypress server and of the Vite dev server the specs load from: one free
    // port this run holds and nobody else has taken.
    port,
    // A failure is a failure.
    retries: 0,
  },
});

if (result.status === "failed") {
  process.stderr.write(`web-component-driver: Cypress failed: ${result.message}\n`);
  process.exit(1);
}

// The JUnit file of the whole group, a suite per spec, written from the run's results: Cypress's own
// junit reporter holds only the last spec of a run. A spec that did not run, or ran no test, is a
// failed case of its own: a file whose import died before its suite was reported, or a spec an import
// error emptied, would otherwise pass as a green run of nothing.
const escape = (text) =>
  String(text).replaceAll("&", "&amp;").replaceAll("<", "&lt;").replaceAll(">", "&gt;").replaceAll('"', "&quot;");
const runBySpec = new Map((result.runs ?? []).map((run) => [run.spec.relative, run]));
const problems = [];
let tests = 0;
let failures = 0;
const suites = specs.map((spec) => {
  const run = runBySpec.get(spec);
  const cases = (run?.tests ?? []).map((test) => {
    const attempt = test.attempts[test.attempts.length - 1];
    return {
      name: test.title.join(" "),
      seconds: (attempt?.duration ?? test.duration ?? 0) / 1000,
      failure: test.state === "failed" ? (test.displayError ?? "failed") : null,
      skipped: test.state !== "passed" && test.state !== "failed",
    };
  });
  if (cases.length === 0 || run.error) {
    const message = run?.error ?? "no test ran";
    cases.push({ name: `${spec} did not run its tests`, seconds: 0, failure: message, skipped: false });
  }
  const failed = cases.filter((test) => test.failure !== null);
  const skipped = cases.filter((test) => test.skipped).length;
  tests += cases.length;
  failures += failed.length;
  for (const test of failed) problems.push(`${spec}: ${test.name}: ${test.failure.split("\n")[0]}`);
  const xml = cases.map((test) => {
    const open = `    <testcase name="${escape(test.name)}" classname="${escape(spec)}" time="${test.seconds}"`;
    if (test.failure !== null) return `${open}>\n      <failure message="${escape(test.failure)}"></failure>\n    </testcase>`;
    if (test.skipped) return `${open}>\n      <skipped/>\n    </testcase>`;
    return `${open} />`;
  });
  const seconds = (run?.stats?.duration ?? 0) / 1000;
  return `  <testsuite name="${escape(spec)}" tests="${cases.length}" failures="${failed.length}" skipped="${skipped}" time="${seconds}">\n${xml.join("\n")}\n  </testsuite>`;
});
writeFileSync(
  process.env.XML_OUTPUT_FILE,
  `<?xml version="1.0" encoding="UTF-8"?>\n<testsuites name="Mocha Tests" tests="${tests}" failures="${failures}">\n${suites.join("\n")}\n</testsuites>\n`,
);

// The dev server and the browser keep the process alive after the run; the exit ends them.
if (problems.length > 0) {
  process.stderr.write(`web-component-driver: ${problems.length} failure(s)\n  ${problems.join("\n  ")}\n`);
  process.exit(1);
}
process.exit(0);
