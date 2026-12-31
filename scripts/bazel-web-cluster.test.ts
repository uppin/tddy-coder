import { describe, expect, test } from "bun:test";
import { Glob } from "bun";
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { isBuiltin } from "node:module";
import { createServer } from "node:net";
import { join } from "node:path";
import { claimPort } from "../bazel/web-component-port.mjs";
import { COMPONENT_SHARDS, componentTestGroups, dealToShards, GROUP_SIZE, shardGroups, shardsToRun, STORYBOOK_SPECS, targets } from "./web-component-groups";

/**
 * The Cypress specs as Bazel tests: which group runs which component spec, which end-to-end specs run
 * against the built Storybook, and the shards of `Web tests` that run them.
 */

type Step = { name?: string; uses?: string; run?: string; if?: string; with?: Record<string, unknown> };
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

/** The strings of the list `key` in the call of `macro` in a BUILD file. */
const listed = (build: string, macro: string, key: string) => {
  const call = new RegExp(`^${macro}\\(([\\s\\S]*?)^\\)`, "m").exec(build)?.[1] ?? "";
  const list = new RegExp(`^ +${key} = \\[([^\\]]*)\\]`, "m").exec(call)?.[1] ?? "";
  return [...list.matchAll(/"([^"]+)"/g)].map((match) => match[1]);
};

/** The npm packages a file imports. A `require` inside a function is not counted: it runs only when that function does. */
const npmImports = (path: string) =>
  new Bun.Transpiler({ loader: "tsx" })
    .scanImports(text(path))
    .filter(({ kind, path: name }) => kind !== "require-call" && !/^(\.|\/|node:|tddy-)/.test(name) && !isBuiltin(name))
    .map(({ path: name }) => name.split("/").slice(0, name.startsWith("@") ? 2 : 1).join("/"));

describe("the npm packages of the component specs", () => {
  // Vite follows a link to the file behind it, which leads out of the sandbox into Bazel's output
  // tree. A package some other target put there is found, so a host that built more than these
  // tests passes with a missing declaration, and a fresh runner does not.
  test("are all declared, so a runner that built nothing else finds them", () => {
    const packages = [...new Glob("packages/*/BUILD.bazel").scanSync({ cwd: ROOT })].filter((path) => /^tddy_component_tests\(/m.test(text(path)));
    const undeclared = packages.flatMap((path) => {
      const directory = path.replace("/BUILD.bazel", "");
      const declared = [...listed(text(path), "tddy_component_tests", "npm_deps"), ...listed(text(path), "tddy_web_package", "npm_deps"), "cypress"];
      const files = [
        ...new Glob(`${directory}/cypress/{component,support}/**/*.{ts,tsx}`).scanSync({ cwd: ROOT }),
        ...["vite.config.ts", "cypress.config.ts"].map((name) => `${directory}/${name}`),
      ];
      return files.flatMap((file) => npmImports(file).filter((name) => !declared.includes(name)).map((name) => `${file}: ${name}`));
    });

    expect(packages.length).toBeGreaterThan(10);
    expect(undeclared).toEqual([]);
  });
});

describe("the port of a component run", () => {
  test("is its own while the run lives: another run that starts at the same place gets another one", async () => {
    const first = await claimPort(1200);
    const second = await claimPort(1200);
    try {
      expect(second.port).not.toBe(first.port);
    } finally {
      await Promise.all([first.release(), second.release()]);
    }
  });

  test("is one that nothing listens on", async () => {
    const free = await claimPort(1300);
    await free.release();
    const other = createServer();
    await new Promise<void>((resolve) => other.listen(free.port, "127.0.0.1", () => resolve()));
    try {
      const claimed = await claimPort((free.port - 20000) / 2);
      await claimed.release();
      expect(claimed.port).not.toBe(free.port);
    } finally {
      other.close();
    }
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

  test("run what the script lists for them, and are red when it lists nothing or fails", () => {
    const run = (shards()?.steps ?? []).find((step) => step.run?.includes("web-component-groups.ts targets"))?.run ?? "exit 0";
    // The step runs against stand-ins: `bun` answers as `listing` says, Bazel writes down what it is given.
    const outcome = (listing: string) => {
      const dir = mkdtempSync(join(tmpdir(), "web-shard-"));
      try {
        mkdirSync(join(dir, "scripts"));
        writeFileSync(join(dir, "bun"), `#!/bin/sh\n${listing}\n`);
        writeFileSync(join(dir, "scripts", "bazel-run.sh"), '#!/bin/sh\nprintf "%s\\n" "$@" > asked\n');
        for (const file of ["bun", "scripts/bazel-run.sh"]) chmodSync(join(dir, file), 0o755);
        // macOS takes seconds to exec a script it has just been written (2.4 s against 20 ms warm), which
        // is most of the test's 5 s: run each stand-in once here, outside what is timed in the step.
        for (const file of ["bun", "scripts/bazel-run.sh"]) Bun.spawnSync([join(dir, file)], { cwd: dir });
        rmSync(join(dir, "asked"), { force: true });
        const script = run.replaceAll("${{ matrix.shard }}", "2");
        const done = Bun.spawnSync(["bash", "-e", "-c", script], { cwd: dir, env: { ...process.env, PATH: `${dir}:${process.env.PATH}` } });
        const asked = join(dir, "asked");
        return { red: done.exitCode !== 0, asked: existsSync(asked) ? readFileSync(asked, "utf8").split("\n").filter((line) => line.startsWith("//")) : [] };
      } finally {
        rmSync(dir, { recursive: true, force: true });
      }
    };

    expect(outcome("echo //packages/a:component-1; echo //packages/b:component-2")).toEqual({ red: false, asked: ["//packages/a:component-1", "//packages/b:component-2"] });
    expect(outcome("exit 0")).toEqual({ red: true, asked: [] });
    expect(outcome("echo //packages/a:component-1; exit 3")).toEqual({ red: true, asked: [] });
  });

  test("of a pull request keep nothing that master's entries hold, those of the same shard included", () => {
    const steps = shards()?.steps ?? [];
    const restores = steps.flatMap((step, at) => (step.uses?.startsWith("actions/cache/restore") ? [at] : []));
    const notes = steps.flatMap((step, at) => (/find .*of-master/.test(step.run ?? "") ? [at] : []));

    // Restored in this order: `Web tests` on master, this shard on master, this shard on the branch.
    expect(restores.length).toBe(3);
    const [ofMaster, ofShard] = notes;
    expect(ofMaster).toBeGreaterThan(restores[0]);
    expect(ofMaster).toBeLessThan(restores[1]);
    expect(ofShard).toBeGreaterThan(restores[1]);
    expect(ofShard).toBeLessThan(restores[2]);
    // On master the shard's own entry must keep them: it is the one the others leave out.
    expect(steps[ofMaster].if).toBeUndefined();
    expect(steps[ofShard].if).toBe("steps.cache.outputs.branch != 'master'");
  });
});

/** The e2e specs that no Bazel target runs: each starts a Rust program, or joins a LiveKit server, or both. */
const E2E_SPECS_OUTSIDE_BAZEL = [
  "app-connect-flow.cy.ts",
  "app-routing-daemon.cy.ts",
  "github-auth-flow.cy.ts",
  "terminal-concurrent-sessions.cy.ts",
  "terminal-echo-interaction.cy.ts",
  "terminal-fullscreen-no-duplicate.cy.ts",
  "terminal-large-segmented-echo.cy.ts",
  "terminal-rendering.cy.ts",
  "terminal-resize-no-duplicate.cy.ts",
  "terminal-selection-persistence.cy.ts",
  "terminal.cy.ts",
];

describe("the end-to-end specs of the dashboard", () => {
  test("run as the Storybook specs of a Bazel test, unless they are known to run on none", () => {
    // Given
    const all = [...new Glob("*.cy.{ts,tsx}").scanSync({ cwd: join(ROOT, "packages/tddy-web/cypress/e2e") })];
    const onBazel = listed(text("packages/tddy-web/BUILD.bazel"), "tddy_storybook_specs", "specs").map((path) => path.replace("cypress/e2e/", ""));

    // Then
    expect(all.filter((spec) => !onBazel.includes(spec)).sort()).toEqual(E2E_SPECS_OUTSIDE_BAZEL);
  });

  test("of the Storybook are the ones the shards are dealt", () => {
    const declared = listed(text("packages/tddy-web/BUILD.bazel"), "tddy_storybook_specs", "specs");

    expect(STORYBOOK_SPECS.specs).toEqual(declared.map((path) => `packages/tddy-web/${path}`));
  });

  test("of the Storybook run in one of the shards", () => {
    // Given
    const all = Array.from({ length: COMPONENT_SHARDS }, (_, index) => index + 1);

    // When
    const listings = all.flatMap((shard) => targets(["--shard", String(shard)], ROOT).split("\n"));

    // Then
    expect(listings.filter((label) => label === "//packages/tddy-web:storybook-specs")).toHaveLength(1);
  });

  test("of the Storybook run when a story, the dashboard or a spec changes, and not for an unrelated package", () => {
    // Given
    const shard = dealToShards(shardGroups(ROOT)).findIndex((groups) => groups.includes(STORYBOOK_SPECS)) + 1;
    const startedBy = (name: string) => shardsToRun([STORYBOOK_SPECS], new Set([name]), 1);

    // Then
    expect(shard).toBeGreaterThan(0);
    expect(startedBy("tddy-storybook")).toEqual([1]);
    expect(startedBy("tddy-web")).toEqual([1]);
    expect(startedBy("tddy-desktop")).toEqual([]);
  });
});
