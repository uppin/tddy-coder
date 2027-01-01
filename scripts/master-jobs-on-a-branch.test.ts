import { describe, expect, test } from "bun:test";
import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { join } from "node:path";

/**
 * Some jobs of release-e2e.yml run only when the profile is `release`, which only master gets. A branch that changes one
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

/** The inputs a manual run of the workflow takes; `workflow_dispatch:` with nothing under it takes none. */
const inputsOf = (file: string) =>
  Object.keys((Bun.YAML.parse(workflow(file)) as { on: { workflow_dispatch: { inputs?: Record<string, unknown> } | null } }).on.workflow_dispatch?.inputs ?? {});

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

  test("release-e2e.yml offers the profile as an input, and the build gate hands it on", () => {
    expect(inputsOf("release-e2e.yml")).toContain("profile");
    expect(workflow("build-gate.yml")).toMatch(/ASKED: \$\{\{ (github\.event\.)?inputs\.profile/);
  });

  test("ci.yml offers no profile: none of its jobs builds the shipped binaries", () => {
    expect(inputsOf("ci.yml")).not.toContain("profile");
    expect(workflow("ci.yml")).not.toContain("inputs.profile");
  });
});
