#!/usr/bin/env bun
/**
 * One real capture through Bazel, for the Bazel check: builds tddy-tools with Bazel, runs `tddy-tools analyze
 * coverage` and `analyze report` on a small crate of this workspace, and reads what they wrote. The capture's own
 * tests stand a fake in for Bazel; only this runs the real query, instrumented build, harnesses and llvm tools.
 *
 *   bun scripts/bazel-coverage-check.ts [--shard <list>]
 *
 * With --shard, a list scripts/bazel-shards.ts wrote, it captures only when that share builds tddy-tools: the
 * capture then costs one shard its own small build, and no runner of its own.
 *
 * TDDY_BAZEL names the launcher for a host that keeps it elsewhere (as for scripts/bazel-run.sh, which builds).
 *
 * Exit status: 0 the capture holds, or another share runs it; 1 it does not hold, with each reason on stderr;
 * 2 usage.
 */
import { spawnSync } from "node:child_process";
import { existsSync, mkdtempSync, readdirSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

const ROOT = join(import.meta.dir, "..");
const TOOLS = "//packages/tddy-tools-cli:tddy-tools-cli";
/** Small, and it has both kinds of harness: unit tests in its library and integration tests beside them. */
const CRATE = "packages/tddy-code-analysis";
const SOURCE = join(ROOT, CRATE, "src/coverage.rs");
const RUN = join(ROOT, "scripts/bazel-run.sh");
/** What scripts/bazel-run.sh gives Bazel, so that the Bazel tddy-tools starts is the one that built it. */
const CLEAN_PATH = "/usr/local/bin:/opt/homebrew/bin:/usr/bin:/bin:/usr/sbin:/sbin";

function fail(problems: string[]): never {
  for (const problem of problems) console.error(`bazel-coverage-check: ${problem}`);
  process.exit(1);
}

function bazel(...args: string[]): string {
  const run = spawnSync("bash", [RUN, ...args], { encoding: "utf8", stdio: ["ignore", "pipe", "inherit"] });
  if (run.status !== 0) fail([`bazel ${args.join(" ")} exited ${run.status}`]);
  return run.stdout.trim();
}

function analyze(tools: string, ...args: string[]): { status: number | null; stderr: string } {
  const env: Record<string, string> = {
    PATH: CLEAN_PATH,
    HOME: process.env.HOME ?? "",
    TMPDIR: process.env.TMPDIR ?? "/tmp",
    USE_BAZEL_VERSION: readFileSync(join(ROOT, ".bazelversion"), "utf8").trim(),
  };
  for (const name of ["USER", "TDDY_BAZEL"]) {
    const value = process.env[name];
    if (value) env[name] = value;
  }
  const run = spawnSync(tools, ["analyze", ...args], { cwd: ROOT, env, encoding: "utf8", maxBuffer: 1 << 28 });
  process.stderr.write(run.stderr ?? String(run.error));
  return { status: run.status, stderr: run.stderr ?? "" };
}

/** Why the capture in `dir` does not show a Bazel capture that works, one line each. */
function problemsOfCapture(dir: string): string[] {
  const perTest = join(dir, "per-test");
  const metas = readdirSync(perTest)
    .filter((name) => name.endsWith(".meta.json"))
    .map((name) => JSON.parse(readFileSync(join(perTest, name), "utf8")) as { spec: string; status: string });
  const problems = metas.filter((meta) => meta.status !== "passed").map((meta) => `a test of ${meta.spec} failed`);
  if (!metas.some((meta) => meta.spec.endsWith("-unit"))) problems.push("no test of the unit harness was captured");
  if (!metas.some((meta) => meta.spec.includes(":test-"))) {
    problems.push("no test of an integration harness was captured");
  }
  const coverage = JSON.parse(readFileSync(join(dir, "rust-coverage-final.json"), "utf8")) as Record<
    string,
    { functions: { count: number }[] }
  >;
  if (!coverage[SOURCE]?.functions.some((entered) => entered.count > 0)) {
    problems.push(`no function of ${SOURCE} was entered: llvm-cov's paths do not map to the repository`);
  }
  return problems;
}

/** Why the capture and its report, written into `dir`, do not hold. */
function problemsIn(tools: string, dir: string): string[] {
  const captured = analyze(tools, "coverage", "--path", CRATE, "--coverage-dir", dir);
  if (captured.status !== 0) return [`analyze coverage exited ${captured.status}`];
  const problems = problemsOfCapture(dir);
  const reported = analyze(tools, "report", "--path", CRATE, "--coverage-dir", dir);
  if (reported.status !== 0) problems.push(`analyze report exited ${reported.status}`);
  else if (!/\([1-9][0-9]* matched /.test(reported.stderr)) {
    problems.push("the report joined no function to its complexity");
  }
  return problems;
}

/** Whether the share of the selection in `list` builds tddy-tools. */
function buildsTools(list: string): boolean {
  return readFileSync(list, "utf8").split("\n").includes(`build ${TOOLS}`);
}

/** The `--shard` list, or `null` to capture here and now. */
function shardList(args: string[]): string | null {
  if (args.length === 0) return null;
  if (args.length === 2 && args[0] === "--shard") return args[1];
  console.error("usage: bun scripts/bazel-coverage-check.ts [--shard <list>]");
  process.exit(2);
}

function main(): void {
  const share = shardList(process.argv.slice(2));
  if (share !== null && !buildsTools(share)) {
    console.log(`bazel-coverage-check: this share builds no ${TOOLS}: the shard that does runs the capture`);
    return;
  }
  bazel("build", TOOLS);
  const tools = join(bazel("info", "bazel-bin"), "packages/tddy-tools-cli/tddy-tools-cli");
  if (!existsSync(tools)) fail([`${TOOLS} built no ${tools}`]);
  const dir = mkdtempSync(join(tmpdir(), "bazel-coverage-check-"));
  let problems: string[];
  try {
    problems = problemsIn(tools, dir);
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
  if (problems.length > 0) fail(problems);
  console.log(`bazel-coverage-check: the Bazel capture of ${CRATE} holds`);
}

main();
