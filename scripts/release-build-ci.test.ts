import { describe, expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";

/**
 * Bazel builds what is released: `./release`, both `Rust build` jobs and the web shards' fixtures stage
 * their binaries through `scripts/bazel-bins.sh`, and none of them runs cargo.
 */

type Step = { name?: string; uses?: string; run?: string };
type Job = { name?: string; steps?: Step[] };

const ROOT = join(import.meta.dir, "..");
const read = (path: string) => readFileSync(join(ROOT, path), "utf8");
const jobsOf = (file: string) =>
  Object.values((Bun.YAML.parse(read(`.github/workflows/${file}`)) as { jobs: Record<string, Job> }).jobs);

const commandsOf = (jobs: Job[]) => jobs.flatMap((job) => job.steps ?? []).map((step) => step.run ?? "").join("\n");
const rustBuilds = () => jobsOf("ci.yml").filter((job) => /^Rust build( \(arm64\))?$/.test(job.name ?? ""));

/** A shell script without its comment lines. */
const codeOf = (script: string) => script.replace(/^\s*#.*$/gm, "");

const A_CARGO_BUILD = /\bcargo\s+(build|b|run|test|nextest)\b/;

describe("the release build", () => {
  test("./release stages the release set through scripts/bazel-bins.sh and runs no cargo", () => {
    // When
    const script = codeOf(read("release"));

    // Then
    expect(script).toMatch(/scripts\/bazel-bins\.sh.*--set release/);
    expect(script).not.toMatch(A_CARGO_BUILD);
  });

  test("both Rust build jobs stage their binaries through scripts/bazel-bins.sh and run no cargo", () => {
    // When
    const jobs = rustBuilds();

    // Then
    expect(jobs).toHaveLength(2);
    expect(jobs.map((job) => commandsOf([job]).includes("scripts/bazel-bins.sh"))).toEqual([true, true]);
    expect(commandsOf(jobs)).not.toMatch(A_CARGO_BUILD);
  });

  test("the dist artifact carries no nix loader closure: its binaries use the system loader", () => {
    // When
    const commands = commandsOf(rustBuilds());

    // Then
    expect(commands).not.toContain("nix-store");
    expect(commands).not.toContain("nix-closure");
  });

  test("the web shards stage tddy-coder and echo_server through scripts/bazel-bins.sh", () => {
    // When
    const commands = commandsOf(jobsOf("web.yml"));

    // Then
    expect(commands).toMatch(/scripts\/bazel-bins\.sh[^\n]*--bin tddy-coder/);
    expect(commands).toMatch(/scripts\/bazel-bins\.sh[^\n]*--bin examples\/echo_server/);
    expect(commands).not.toMatch(A_CARGO_BUILD);
  });

  test("the echo_server example is a Bazel target", () => {
    // When
    const build = read("packages/tddy-livekit/BUILD.bazel");

    // Then
    expect(build).toMatch(/examples = \{[^}]*"echo_server": "examples\/echo_server\.rs"/);
  });
});
