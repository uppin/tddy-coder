import { describe, expect, test } from "bun:test";
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";

/**
 * The web checks are the Bazel checks of bazel-web.yml, which select the packages' targets by their
 * tags, so no per-package workflow exists.
 */

const REPO_ROOT = join(import.meta.dir, "..");
const WORKFLOWS = join(REPO_ROOT, ".github", "workflows");
const read = (file: string) => readFileSync(join(WORKFLOWS, file), "utf8");
const workflow = (file: string) => Bun.YAML.parse(read(file)) as { jobs: Record<string, { name?: string }> };
const jobs = (of: { jobs: Record<string, { name?: string }> }) => Object.values(of.jobs);

describe("web workflows", () => {
  test("no per-package web workflow and no shared package workflow is left", () => {
    // When
    const leftovers = readdirSync(WORKFLOWS).filter((file) => /^web-.+\.yml$/.test(file));

    // Then
    expect(leftovers).toEqual([]);
  });

  test("Web lint and Web build are the Bazel web checks, beside Web tests", () => {
    // Given
    const bazelWeb = workflow("bazel-web.yml");

    // Then
    const names = jobs(bazelWeb).map((job) => job.name);
    expect(names).toContain("Web lint");
    expect(names).toContain("Web build");
  });

  test("ci.yml does not run the web suites", () => {
    expect(read("ci.yml")).not.toMatch(/^\s{2}web:\s*$/m);
  });
});
