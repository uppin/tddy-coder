import { describe, expect, test } from "bun:test";
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";

/** The static Storybook is a Bazel target, and `Web build` builds it with the dashboard. */

type Job = { name?: string; steps?: { run?: string }[] };

const ROOT = join(import.meta.dir, "..");
const text = (path: string) => (existsSync(join(ROOT, path)) ? readFileSync(join(ROOT, path), "utf8") : "");
const STORYBOOK = "//packages/tddy-storybook:static";

describe("the static Storybook", () => {
  test("is a target of the package that wires the stories", () => {
    expect(text("packages/tddy-storybook/BUILD.bazel")).toMatch(/tddy_storybook_bundle\(\s*name = "static"/);
  });

  test("fails to build when a story file is missing from it", () => {
    expect(text("packages/tddy-storybook/BUILD.bazel")).toContain('name = "every_story_is_in_it"');
  });

  test("reports nothing to its vendor while it is built", () => {
    expect(text("packages/tddy-storybook/.storybook/main.ts")).toContain("disableTelemetry: true");
  });

  test("is built by Web build, not by a workflow of its own", () => {
    const jobs = (Bun.YAML.parse(text(".github/workflows/bazel-web.yml")) as { jobs: Record<string, Job> }).jobs;
    const build = Object.values(jobs).find((job) => job.name === "Web build");

    expect((build?.steps ?? []).map((step) => step.run ?? "").join("\n")).toContain(STORYBOOK);
    expect(existsSync(join(ROOT, ".github/workflows/storybook.yml"))).toBe(false);
  });
});
