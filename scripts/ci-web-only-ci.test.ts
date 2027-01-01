import { describe, expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";

/**
 * The workflow shape of the web-only fast paths (#ci-web-only 1/1): the build gate exposes the
 * classifier's mode, Generated code is not guarded by it, the web
 * shards stage snapshot binaries instead of compiling Rust on a web-only run, and the snapshot
 * staging carries the echo_server example the LiveKit web specs exec.
 *
 * These assertions read the workflows as data (Bun.YAML), so they pin properties, not step text.
 *
 * Plan: docs/dev/1-WIP/2026-12-12-ci-web-only-snapshot.md (AC1, AC3–AC5)
 */

type Job = { name?: string; if?: string; needs?: string | string[]; steps?: Array<{ name?: string; run?: string }> };
type Workflow = { jobs: Record<string, Job> };

const WORKFLOWS = join(import.meta.dir, "..", ".github", "workflows");
const workflow = (file: string) =>
  Bun.YAML.parse(readFileSync(join(WORKFLOWS, file), "utf8")) as Workflow & {
    on: { workflow_call?: { outputs?: Record<string, { value?: string }> } };
  };
const text = (file: string) => readFileSync(join(WORKFLOWS, file), "utf8");

describe("web-only CI wiring", () => {
  test("the build gate exposes the classifier mode beside build and profile", () => {
    // Given
    const gate = workflow("build-gate.yml");

    // Then
    expect(gate.on.workflow_call?.outputs?.mode?.value ?? "").toContain("jobs.decide.outputs.mode");
    expect(text("build-gate.yml")).toContain("scripts/ci-web-only.ts");
  });

  test("Generated code is not guarded by the mode", () => {
    // Given
    const ci = workflow("ci.yml");

    // Then
    expect(ci.jobs["generated-code"]?.if ?? "").not.toContain("outputs.mode");
  });

  test("the tests of the CI scripts run whenever the gate builds, whatever changed: they read files all over the repository", () => {
    // When
    const { gate, "generated-code": scriptTests } = workflow("ci.yml").jobs;

    // Then
    expect(gate.if).toBeUndefined();
    expect(scriptTests.needs).toBe("gate");
    expect(scriptTests.if).toBe("needs.gate.outputs.build == 'true'");
  });

  test("the snapshot staging includes examples/echo_server", () => {
    // Given
    const ci = text("release-e2e.yml");

    // Then
    expect(ci).toContain("examples/echo_server");
    expect(ci).toMatch(/echo_server[\s\S]{0,200}release-set|release-set[\s\S]{0,200}echo_server/);
  });

  test("docs-only runs skip Web build and every web test job but keep Web lint", () => {
    // Given
    const bazelWeb = workflow("bazel-web.yml");

    // Then — both are Bazel checks, and no docs-only condition holds `Web lint` back
    expect(bazelWeb.jobs["web-test-shard"]?.if ?? "").toContain("docs-only");
    expect(bazelWeb.jobs["web-lint"]?.if ?? "").not.toContain("docs-only");
    expect(bazelWeb.jobs["web-build"]?.if ?? "").toContain("docs-only");
  });
});
