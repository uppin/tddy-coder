import { describe, expect, test } from "bun:test";
import { readdirSync, readFileSync, existsSync } from "node:fs";
import { join } from "node:path";

/**
 * Bazel builds what is released: `./release`, the jobs that build shipped binaries and the web shards' fixtures stage
 * their binaries through `scripts/bazel-bins.sh`, and none of them runs cargo.
 */

type Step = { name?: string; uses?: string; run?: string; with?: Record<string, unknown> };
type Job = { name?: string; steps?: Step[] };

const ROOT = join(import.meta.dir, "..");
const read = (path: string) => readFileSync(join(ROOT, path), "utf8");
const jobsOf = (file: string) =>
  Object.values((Bun.YAML.parse(read(`.github/workflows/${file}`)) as { jobs: Record<string, Job> }).jobs);

const commandsOf = (jobs: Job[]) => jobs.flatMap((job) => job.steps ?? []).map((step) => step.run ?? "").join("\n");
const jobOf = (file: string, key: string) => (Bun.YAML.parse(read(`.github/workflows/${file}`)) as { jobs: Record<string, Job> }).jobs[key] ?? {};
/** The release build, and the build of the binaries the VM tests install. */
const rustBuilds = () => [jobOf("release-e2e.yml", "build"), jobOf("ci.yml", "rust-build")];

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

  test("the jobs that build shipped binaries stage their binaries through scripts/bazel-bins.sh and run no cargo", () => {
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

  test("they and the web shards restore the Bazel cache under the keys bazel.yml saves", () => {
    // Given
    const action = Bun.YAML.parse(read(".github/actions/bazel-setup/action.yml")) as { runs: { steps: Step[] } };
    const restoreOf = (steps: Step[]) => steps.find((step) => step.uses?.startsWith("actions/cache/restore"))?.with;

    // When
    const restored = restoreOf(jobsOf("bazel.yml").flatMap((job) => job.steps ?? []));

    // Then
    expect(restored).toBeDefined();
    expect(restoreOf(action.runs.steps)).toEqual(restored);
    for (const job of [
      ...rustBuilds(),
      ...jobsOf("ci.yml").filter((job) => job.name === "Rust LiveKit e2e tests"),
      ...jobsOf("web.yml").filter((job) => commandsOf([job]).includes("bazel-bins")),
    ]) {
      expect(job.steps?.map((step) => step.uses)).toContain("./.github/actions/bazel-setup");
    }
  });

  test("Bazel compiles in the version the manifests declare", () => {
    // Given
    const manifests = readdirSync(join(ROOT, "packages"))
      .map((name) => join(ROOT, "packages", name, "Cargo.toml"))
      .filter((path) => existsSync(path));

    // When
    const declared = new Set(manifests.map((path) => /^version = "([^"]+)"/m.exec(readFileSync(path, "utf8"))?.[1]));

    // Then
    const compiled = /^_VERSION = "([^"]+)"$/m.exec(read("bazel/rust.bzl"))?.[1];
    expect([...declared]).toEqual([compiled]);
  });

  test("the echo_server example is a Bazel target", () => {
    // When
    const build = read("packages/tddy-livekit-compat-tests/BUILD.bazel");

    // Then
    expect(build).toMatch(/examples = \{[^}]*"echo_server": "examples\/echo_server\.rs"/);
  });
});
