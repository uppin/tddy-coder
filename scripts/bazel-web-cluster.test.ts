import { describe, expect, test } from "bun:test";
import { Glob } from "bun";
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { COMPONENT_SHARDS, componentTestGroups, dealToShards, GROUP_SIZE, shardsToRun } from "./web-component-groups";

/**
 * The Cypress component tests as Bazel tests: which group runs which spec, and the shards of
 * `Web tests` that run the groups.
 */

type Step = { uses?: string; run?: string; if?: string; with?: Record<string, unknown> };
type Job = { name?: string; if?: string; strategy?: { "fail-fast"?: boolean; matrix?: Record<string, unknown[]> }; steps?: Step[] };

const ROOT = join(import.meta.dir, "..");
const text = (path: string) => readFileSync(join(ROOT, path), "utf8");
const specs = () =>
  [...new Glob("packages/*/cypress/component/**/*.cy.{ts,tsx}").scanSync({ cwd: ROOT })].filter((path) => !path.includes("node_modules")).sort();
const packageOf = (spec: string) => spec.split("/")[1];

/** Their specs start a Rust program, so they are not in the plain cluster. */
const NEEDS_RUST = ["tddy-livekit-rpc-web"];

const shards = () => {
  const jobs = (Bun.YAML.parse(text(".github/workflows/bazel-web.yml")) as { jobs: Record<string, Job> }).jobs;
  return Object.values(jobs).find((job) => job.name?.startsWith("Web test shard"));
};

describe("the groups of component specs", () => {
  test("cut with the same size in Starlark and here, so both deals agree", () => {
    const starlark = /^COMPONENT_GROUP_SIZE = (\d+)$/m.exec(text("bazel/web.bzl"));

    expect(starlark).not.toBeNull();
    expect(Number(starlark![1])).toBe(GROUP_SIZE);
  });

  test("hold every spec exactly once", () => {
    const plain = specs().filter((spec) => !NEEDS_RUST.includes(packageOf(spec)));

    expect(plain.length).toBeGreaterThan(400);
    expect(componentTestGroups(plain).flatMap((group) => group.specs).sort()).toEqual(plain);
  });

  test("never mix two packages, so a change reruns only the packages it reaches", () => {
    const groups = componentTestGroups(["packages/tddy-ui-web/cypress/component/A.cy.tsx", "packages/tddy-chat-web/cypress/component/B.cy.tsx"]);

    expect(groups.map((group) => group.package).sort()).toEqual(["tddy-chat-web", "tddy-ui-web"]);
  });

  test("stay the same when a spec is added to another package", () => {
    const chat = ["packages/tddy-chat-web/cypress/component/B.cy.tsx"];
    const grown = [...chat, "packages/tddy-ui-web/cypress/component/A.cy.tsx"];

    expect(componentTestGroups(grown).filter((group) => group.package === "tddy-chat-web")).toEqual(componentTestGroups(chat));
  });

  test("are declared by every package that has specs", () => {
    const packages = [...new Set(specs().map(packageOf))].filter((name) => !NEEDS_RUST.includes(name));
    const without = packages.filter((name) => {
      const file = join(ROOT, "packages", name, "BUILD.bazel");
      return !existsSync(file) || !readFileSync(file, "utf8").includes("tddy_component_tests(");
    });

    expect(without).toEqual([]);
  });
});

describe("the shards of Web tests", () => {
  const plain = () => componentTestGroups(specs().filter((spec) => !NEEDS_RUST.includes(packageOf(spec))));

  test("run side by side, and a red one does not hide the others", () => {
    expect(COMPONENT_SHARDS).toBeGreaterThan(1);
    expect(String(shards()?.strategy?.matrix?.shard)).toContain("fromJSON(needs.");
    expect(shards()?.strategy?.["fail-fast"]).toBe(false);
  });

  test("hold every group once, and none much more than its share of the specs", () => {
    const dealt = dealToShards(plain());
    const sizes = dealt.map((groups) => groups.flatMap((group) => group.specs).length);

    expect(dealt.length).toBe(COMPONENT_SHARDS);
    expect(dealt.flat().map((group) => `${group.package} ${group.index}`).sort()).toEqual(plain().map((group) => `${group.package} ${group.index}`).sort());
    expect(Math.max(...sizes)).toBeLessThan((1.2 * sizes.reduce((sum, size) => sum + size, 0)) / COMPONENT_SHARDS);
  });

  test("start only where a group of an affected package is", () => {
    const groups = plain();
    const all = Array.from({ length: COMPONENT_SHARDS }, (_, index) => index + 1);
    const holdingUi = all.filter((shard) => dealToShards(groups)[shard - 1].some((group) => group.package === "tddy-ui-web"));

    expect(shardsToRun(groups, new Set())).toEqual([]);
    expect(shardsToRun(groups, new Set(["tddy-ui-web"]))).toEqual(holdingUi);
    expect(shardsToRun(groups, new Set(groups.map((group) => group.package)))).toEqual(all);
  });

  test("start from master's results and from their own earlier ones, and keep what a red run has", () => {
    const restore = shards()?.steps?.find((step) => step.uses?.startsWith("actions/cache/restore"));
    const save = shards()?.steps?.find((step) => step.uses?.startsWith("actions/cache/save"));

    expect(String(restore?.with?.["restore-keys"])).toContain("master");
    expect(String(save?.with?.key)).toContain("matrix.shard");
    expect(save?.if).toContain("!cancelled()");
  });

  test("replace the ones of the old workflow", () => {
    expect(text(".github/workflows/web.yml")).not.toContain("Web tests shard");
  });
});
