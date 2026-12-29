import { describe, expect, test } from "bun:test";
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";

/**
 * Bazel builds the dashboard bundle (`//packages/tddy-web:dist`), and whatever ships it takes it from
 * that target: the production desktop app embeds it, and a release builds it with the binaries.
 */

type Step = { name?: string; uses?: string; run?: string; with?: Record<string, unknown> };
type Job = { name?: string; needs?: string | string[]; steps?: Step[] };

const ROOT = join(import.meta.dir, "..");
const text = (path: string) => readFileSync(join(ROOT, path), "utf8");
const jobsOf = (file: string) => (Bun.YAML.parse(text(`.github/workflows/${file}`)) as { jobs: Record<string, Job> }).jobs;
const commands = (job: Job) => (job.steps ?? []).map((step) => step.run ?? "").join("\n");
const BUNDLE = "//packages/tddy-web:dist";

describe("the bundle target", () => {
  test("is built from the sources, not read from a folder something else filled", () => {
    const build = text("packages/tddy-web/BUILD.bazel");

    expect(build).toMatch(/tddy_web_bundle\(\s*name = "dist"/);
    expect(build).not.toContain('glob(["dist/');
  });

  test("builds on every checkout, so nothing that embeds it is ever skipped", () => {
    expect(text("packages/tddy-web/BUILD.bazel")).not.toContain("incompatible");
  });

  test("is what the production desktop app embeds", () => {
    expect(text("packages/tddy-desktop/src-tauri/BUILD.bazel")).toContain(`"${BUNDLE}"`);
  });
});

describe("a release", () => {
  const release = () => jobsOf("release-e2e.yml");

  test("builds the bundle in the job that builds the binaries", () => {
    expect(commands(release().build)).toContain(BUNDLE);
  });

  test("has no job of its own for the bundle, and none that waits for one", () => {
    const waiting = Object.entries(release()).filter(([, job]) => [job.needs ?? []].flat().includes("web-bundle"));

    expect(Object.keys(release())).not.toContain("web-bundle");
    expect(waiting.map(([key]) => key)).toEqual([]);
  });

  test("builds it nowhere with bun", () => {
    const withBun = Object.entries(release()).filter(([, job]) => commands(job).includes("bun run build"));

    expect(withBun.map(([key]) => key)).toEqual([]);
  });

  test("on a developer's machine takes it from Bazel too", () => {
    expect(text("release")).not.toContain("bun run build");
    expect(text("publish.sh")).not.toContain("bun run build");
  });
});

describe("Web build", () => {
  test("is a check of the web workflow, and of no other", () => {
    const names = (file: string) => Object.values(jobsOf(file)).map((job) => job.name);

    expect(names("bazel-web.yml")).toContain("Web build");
    const others = readdirSync(join(ROOT, ".github/workflows")).filter((file) => file !== "bazel-web.yml");
    expect(others.flatMap(names)).not.toContain("Web build");
  });

  test("stages the bundle with the script the releases use", () => {
    const build = Object.values(jobsOf("bazel-web.yml")).find((job) => job.name === "Web build");

    expect(JSON.stringify(build)).toContain("scripts/bazel-web-dist.sh --out");
  });
});

describe("the build id", () => {
  const scripts = () => (JSON.parse(text("packages/tddy-web/package.json")) as { scripts: Record<string, string> }).scripts;

  test("is written into the checkout by nothing that runs before a build", () => {
    expect(Object.keys(scripts())).not.toContain("prebuild");
  });

  test("is given to a bundle of bun by the build's own config", () => {
    expect(scripts().build).toBe("vite build --config vite.build.config.ts");
  });

  test("is `development` in the checkout", () => {
    expect(text("packages/tddy-web/src/buildId.ts")).toContain('export const BUILD_ID = "development";');
  });
});
