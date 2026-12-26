import { describe, expect, test } from "bun:test";
import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { join } from "node:path";

/**
 * Six CI jobs run only when the profile is `release`, which only master gets. A branch that changes one
 * of them needs a way to run it before it lands: a manual run that asks for the release profile.
 */

const ROOT = join(import.meta.dir, "..");
const workflow = (file: string) => readFileSync(join(ROOT, ".github", "workflows", file), "utf8");

/** What `scripts/ci-profile.sh` decides for a run of the branch `feature/x`. */
function profileOf(run: { event: string; asked?: string }) {
  const decided = spawnSync("bash", [join(import.meta.dir, "ci-profile.sh")], {
    env: { PATH: process.env.PATH, EVENT: run.event, REF: "refs/heads/feature/x", ASKED: run.asked ?? "" },
    encoding: "utf8",
  });
  return { status: decided.status, stdout: decided.stdout.trim(), stderr: decided.stderr };
}

describe("a manual CI run on a branch", () => {
  test("builds release when it asks for it", () => {
    expect(profileOf({ event: "workflow_dispatch", asked: "release" }).stdout).toBe("profile=release");
  });

  test("builds debug when it asks for nothing", () => {
    expect(profileOf({ event: "workflow_dispatch" }).stdout).toBe("profile=debug");
  });

  test("is refused when it asks for a profile nobody defined", () => {
    // When
    const decided = profileOf({ event: "workflow_dispatch", asked: "fast" });

    // Then
    expect(decided.status).not.toBe(0);
    expect(decided.stderr).toContain("fast");
  });

  test("offers the profile as an input, and the build gate hands it on", () => {
    // Given
    const ci = Bun.YAML.parse(workflow("ci.yml")) as {
      on: { workflow_dispatch: { inputs: Record<string, unknown> } };
    };

    // Then
    expect(Object.keys(ci.on.workflow_dispatch.inputs)).toContain("profile");
    expect(workflow("build-gate.yml")).toMatch(/ASKED: \$\{\{ (github\.event\.)?inputs\.profile/);
  });
});
