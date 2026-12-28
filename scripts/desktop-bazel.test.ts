import { describe, expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";

/** Tddy Desktop is compiled by Bazel wherever it is built: released, developed and snapshotted. */

type Step = { uses?: string; run?: string };
type Job = { name?: string; steps?: Step[] };

const ROOT = join(import.meta.dir, "..");
const read = (path: string) => readFileSync(join(ROOT, path), "utf8");

/** A shell script without its comment lines. */
const codeOf = (path: string) => read(path).replace(/^\s*#.*$/gm, "");
const A_TAURI_BUILD = /desktop:build|tauri (build|dev)|--filter tddy-desktop dev/;

const snapshotJobs = () =>
  Object.values((Bun.YAML.parse(read(".github/workflows/release-e2e.yml")) as { jobs: Record<string, Job> }).jobs).filter((job) =>
    job.name?.startsWith("Snapshot desktop ("),
  );
const stepsOf = (jobs: Job[]) => jobs.flatMap((job) => job.steps ?? []);
const commandsOf = (jobs: Job[]) => stepsOf(jobs).map((step) => step.run ?? "").join("\n");

describe("the production binary", () => {
  test("is a target of its own that embeds the web bundle", () => {
    // When
    const build = read("packages/tddy-desktop/src-tauri/BUILD.bazel");

    // Then
    expect(build).toContain('"tddy-desktop-production"');
    expect(build).toContain("custom-protocol");
  });

  test("a build of the whole workspace passes over it: `manual`, and out of the Rust checks with the bundle", () => {
    // Given
    const build = read("packages/tddy-desktop/src-tauri/BUILD.bazel");
    const rules = build.match(/^rust_\w+\(\n[\s\S]*?^\)/gm) ?? [];

    // When
    const production = rules.filter((rule) => /name = "tddy-desktop-production/.test(rule));

    // Then: the two production targets stay `manual`, so neither the Bazel check's selection nor the
    // lint names them. The bundle target they embed is a web target instead of an incompatible
    // filegroup, so it builds on every checkout, and no Rust check builds it (scripts/bazel-affected.ts).
    expect(production).toHaveLength(2);
    expect(production.filter((rule) => !rule.includes('tags = ["manual"]'))).toEqual([]);
    expect(build).toContain('compile_data = _LIB_COMPILE_DATA + ["//packages/tddy-web:dist"]');
    const dist = read("packages/tddy-web/BUILD.bazel").match(/^tddy_web_bundle\(\n[\s\S]*?^\)/m)?.[0] ?? "";
    expect(dist).not.toContain("manual");
    expect(dist).toContain('tags = ["web"]');
  });
});

describe("the desktop builds", () => {
  test("./release --desktop bundles the Bazel-built binary and runs no tauri build", () => {
    expect(codeOf("release")).toContain("scripts/bundle-desktop.sh");
    expect(codeOf("release")).not.toMatch(A_TAURI_BUILD);
  });

  test("./desktop-dev starts the Bazel-built binary and runs no tauri dev", () => {
    expect(codeOf("desktop-dev")).toContain("//packages/tddy-desktop/src-tauri:bin-tddy-desktop");
    expect(codeOf("desktop-dev")).not.toMatch(A_TAURI_BUILD);
  });

  test("both Snapshot desktop jobs bundle the Bazel-built binary", () => {
    // When
    const jobs = snapshotJobs();

    // Then
    expect(jobs).toHaveLength(2);
    expect(jobs.map((job) => commandsOf([job]).includes("scripts/bundle-desktop.sh"))).toEqual([true, true]);
    expect(commandsOf(jobs)).not.toMatch(A_TAURI_BUILD);
  });

  test("the Snapshot desktop jobs install no Rust toolchain", () => {
    expect(stepsOf(snapshotJobs()).filter((step) => /rust-toolchain|webrtc-prebuilt/.test(step.uses ?? ""))).toEqual([]);
  });
});
