import { afterEach, beforeEach, describe, expect, test } from "bun:test";
import { spawnSync } from "node:child_process";
import { chmodSync, copyFileSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";

/**
 * `scripts/bazel-host-registry.sh` points Bazel's npm downloads at the registry a host's own npm
 * settings name. It writes to the home directory only, so every worktree of the host gets it, and it
 * never leaves a way back to the public registry.
 */

const SCRIPT = join(import.meta.dir, "bazel-host-registry.sh");
const PRIVATE = "https://npm.example.test";
const DOWNLOADS = ".config/bazel/downloads.cfg";
/** What the repository's scripts read of the host's Bazel settings: they ignore `~/.bazelrc`. */
const HOST_SETTINGS = ".config/bazel/tddy.bazelrc";

let home: string;
beforeEach(() => {
  home = mkdtempSync(join(tmpdir(), "bazel-host-registry-"));
});
afterEach(() => rmSync(home, { recursive: true, force: true }));

const given = (file: string, content: string) => {
  mkdirSync(dirname(join(home, file)), { recursive: true });
  writeFileSync(join(home, file), content);
};
const read = (file: string) => (existsSync(join(home, file)) ? readFileSync(join(home, file), "utf8") : "");
const setUp = () => {
  const run = spawnSync("bash", [SCRIPT], { env: { HOME: home, PATH: process.env.PATH ?? "" }, encoding: "utf8" });
  return { status: run.status, said: run.stdout + run.stderr };
};

describe("a host with a private npm registry", () => {
  beforeEach(() => given(".npmrc", `registry=${PRIVATE}/\n`));

  test("gets that registry for Bazel's npm downloads", () => {
    expect(setUp().status).toBe(0);

    expect(read(DOWNLOADS)).toContain("rewrite registry.npmjs.org/(.*) npm.example.test/$1");
    expect(read(HOST_SETTINGS)).toContain(`common --downloader_config=${join(home, DOWNLOADS)}`);
  });

  test("has it in a plain `bazel` as well", () => {
    setUp();

    expect(read(".bazelrc")).toContain(`try-import ${join(home, HOST_SETTINGS)}`);
  });

  test("has it in every Bazel run of the repository's scripts", () => {
    setUp();
    given("bazel", '#!/usr/bin/env bash\necho "$@"\n');
    chmodSync(join(home, "bazel"), 0o755);

    const run = spawnSync("bash", [join(import.meta.dir, "bazel-run.sh"), "info"], {
      env: { HOME: home, PATH: process.env.PATH ?? "", TDDY_BAZEL: join(home, "bazel") },
      encoding: "utf8",
    });

    expect(run.stdout).toContain(`--bazelrc=${join(home, HOST_SETTINGS)}`);
  });

  test("can no longer reach the public registry, so nothing falls back to it", () => {
    setUp();

    expect(read(DOWNLOADS).split("\n")).toContain("block registry.npmjs.org");
  });

  test("is left as it is by a second run", () => {
    setUp();
    const first = [read(DOWNLOADS), read(HOST_SETTINGS), read(".bazelrc")];

    expect(setUp().status).toBe(0);

    expect([read(DOWNLOADS), read(HOST_SETTINGS), read(".bazelrc")]).toEqual(first);
  });

  test("keeps the bazelrc lines and the crates redirect it already has", () => {
    const crates = join(home, "crates.cfg");
    given("crates.cfg", "rewrite static.crates.io/crates/(.*) 127.0.0.1:3080/$1\nblock static.crates.io\n");
    given(".bazelrc", `build --config=coder\ncommon --downloader_config=${crates}\n`);

    expect(setUp().status).toBe(0);

    expect(read(".bazelrc")).toContain("build --config=coder");
    expect(read(DOWNLOADS)).toContain("rewrite static.crates.io/crates/(.*) 127.0.0.1:3080/$1");
    expect(read(DOWNLOADS)).toContain("block static.crates.io");
  });

  test("keeps the crates redirect of the worktree it is set up in", () => {
    // Bazel obeys one downloader file, the last one named, and the host's settings are read last.
    given("crates.cfg", "rewrite static.crates.io/crates/(.*) 127.0.0.1:3080/$1\nblock static.crates.io\n");
    given("worktree/user.bazelrc", `common --downloader_config=${join(home, "crates.cfg")}\n`);
    given("worktree/scripts/bazel-host-registry.sh", "");
    copyFileSync(SCRIPT, join(home, "worktree/scripts/bazel-host-registry.sh"));

    const run = spawnSync("bash", [join(home, "worktree/scripts/bazel-host-registry.sh")], {
      env: { HOME: home, PATH: process.env.PATH ?? "" },
      encoding: "utf8",
    });

    expect(run.status).toBe(0);
    expect(read(DOWNLOADS).split("\n")).toContain("block static.crates.io");
    expect(read(DOWNLOADS).split("\n")).toContain("block registry.npmjs.org");
  });

  test("never has a token of its npm settings copied", () => {
    given(".npmrc", `registry=${PRIVATE}/\n//npm.example.test/:_authToken=not-a-real-token\n`);

    const { said } = setUp();

    expect(read(DOWNLOADS)).toContain("npm.example.test");
    expect(said + read(DOWNLOADS) + read(HOST_SETTINGS) + read(".bazelrc")).not.toContain("not-a-real-token");
  });
});

describe("a host without a private npm registry", () => {
  test.each([
    ["no npm settings", undefined],
    ["the public registry", "registry=https://registry.npmjs.org/\n"],
  ])("is told so and nothing is written: %s", (_case, npmrc) => {
    if (npmrc) given(".npmrc", npmrc);

    const { status, said } = setUp();

    expect(status).not.toBe(0);
    expect(said).toContain("no private npm registry");
    expect(read(DOWNLOADS) + read(HOST_SETTINGS) + read(".bazelrc")).toBe("");
  });
});

describe("a host whose registry was never set", () => {
  test("runs the repository's scripts without a host file", () => {
    given("bazel", '#!/usr/bin/env bash\necho "$@"\n');
    chmodSync(join(home, "bazel"), 0o755);

    const run = spawnSync("bash", [join(import.meta.dir, "bazel-run.sh"), "info"], {
      env: { HOME: home, PATH: process.env.PATH ?? "", TDDY_BAZEL: join(home, "bazel") },
      encoding: "utf8",
    });

    expect(run.stdout.trim()).toBe("--nohome_rc info");
  });
});

describe("the repository's scripts", () => {
  // bazel-cache-gc.sh only stops a server, which downloads nothing.
  test("start Bazel in one place, the one that passes the host's settings on", () => {
    const starters = readdirSync(import.meta.dir)
      .filter((name) => name.endsWith(".sh"))
      .filter((name) => /^[^#]*--nohome_rc/m.test(readFileSync(join(import.meta.dir, name), "utf8")));

    expect(starters.filter((name) => name !== "bazel-cache-gc.sh")).toEqual(["bazel-run.sh"]);
  });
});
