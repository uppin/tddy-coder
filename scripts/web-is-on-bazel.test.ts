import { describe, expect, test } from "bun:test";
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";

/** Bazel is the only thing that builds and tests the web packages; `bun install` stays for the dev servers. */

const ROOT = join(import.meta.dir, "..");
const text = (path: string) => readFileSync(join(ROOT, path), "utf8");
const manifests = () =>
  readdirSync(join(ROOT, "packages"))
    .filter((name) => existsSync(join(ROOT, "packages", name, "package.json")))
    .map((name) => ({ name, manifest: JSON.parse(text(`packages/${name}/package.json`)) as { scripts?: Record<string, string>; tddyCi?: unknown } }));

describe("the web packages", () => {
  test("have no second way to be built and tested on CI", () => {
    const left = ["web.yml", "storybook.yml"].map((file) => `.github/workflows/${file}`).concat(["scripts/web-ci.ts", "scripts/web-affected.ts", "scripts/web-lint-exclusions.json"]);

    expect(left.filter((path) => existsSync(join(ROOT, path)))).toEqual([]);
  });

  test("have no script that only CI ran", () => {
    const withCiScripts = manifests().filter(({ manifest }) => Object.keys(manifest.scripts ?? {}).some((script) => script.endsWith(":ci")) || manifest.tddyCi !== undefined);

    expect(withCiScripts.map(({ name }) => name)).toEqual([]);
  });

  test("are tested by a workflow that installs no npm packages", () => {
    expect(text(".github/workflows/bazel-web.yml")).not.toContain("bun install");
  });

  test("have one documented command to test one of them", () => {
    expect(text("AGENTS.md")).toContain("bazel-run.sh test //packages/tddy-ui-web");
  });

  test("keep bun for the dev servers", () => {
    expect(text("package.json")).toContain('"workspaces"');
  });
});
