import { afterEach, describe, expect, test } from "bun:test";
import { spawnSync } from "node:child_process";
import {
  chmodSync,
  copyFileSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  realpathSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { aFakeBazel, type FakeBazel } from "./fixtures/fake-bazel";

/** The commands developers type build Rust with Bazel. */

const ROOT = join(import.meta.dir, "..");

/** A shell script without its comment lines. */
const codeOf = (path: string) => readFileSync(join(ROOT, path), "utf8").replace(/^\s*#.*$/gm, "");

const A_CARGO_BUILD = /\bcargo\s+(build|run|test|nextest)\b/;

describe("developer scripts", () => {
  test.each(["test", "verify", "web-dev", "desktop-dev", "run-index-daemon", "snapshot-mode", "claude-sandbox"])(
    "./%s builds nothing with cargo",
    (script) => {
      expect(codeOf(script)).not.toMatch(A_CARGO_BUILD);
    },
  );

  test.each(["test", "verify"])("./%s runs its tests through scripts/bazel-test.sh", (script) => {
    expect(codeOf(script)).toContain("scripts/bazel-test.sh");
  });

  test.each(["web-dev", "desktop-dev", "run-index-daemon", "claude-sandbox"])(
    "./%s stages the binaries it starts through scripts/bazel-bins.sh",
    (script) => {
      expect(codeOf(script)).toContain("scripts/bazel-bins.sh");
    },
  );
});

/** The name of the user running the tests, asked of the process: the environment may not say. */
const THE_USER = spawnSync("id", ["-un"], { encoding: "utf8" }).stdout.trim();

/** The rows of `bazel/binaries.tsv` in `set`. */
const rowsOfSet = (set: string) =>
  readFileSync(join(ROOT, "bazel", "binaries.tsv"), "utf8")
    .split("\n")
    .filter((line) => line !== "" && !line.startsWith("#"))
    .map((line) => line.split("\t"))
    .filter(([, , sets]) => sets.split(",").includes(set))
    .map(([name, label]) => ({ name, label }));

const DAEMON = { name: "tddy-daemon", label: "//packages/tddy-daemon:bin-tddy-daemon" };

/** What the daemon Bazel "built" says when a launcher starts it: that it ran, and as which user. */
const A_DAEMON = '#!/bin/sh\necho stub-daemon\ncat "$(dirname "$2")/users.yaml"\n';

/** The development binary `desktop-dev` stages by label (`--label`), beside the `dev` set. */
const DESKTOP_APP = {
  name: "tddy-desktop",
  label: "//packages/tddy-desktop/src-tauri:bin-tddy-desktop",
};

/** A Bazel that builds the daemon, the whole `dev` set and the desktop development binary. */
function aBazelThatBuildsTheStack(exits: Record<string, number> = {}): FakeBazel {
  const rows = [DAEMON, DESKTOP_APP, ...rowsOfSet("dev")];
  const pathOf = (name: string) => `bazel-out/k8-fastbuild/bin/${name}`;
  return aFakeBazel({
    exits,
    reports: Object.fromEntries(rows.map(({ name, label }) => [label, pathOf(name)])),
    built: Object.fromEntries(
      rows.map(({ name }) => [
        pathOf(name),
        name === DAEMON.name
          ? A_DAEMON
          : // The desktop app is started, like the daemon: it must run and leave the shell.
            '#!/bin/sh\necho started "$0" "$@"\n',
      ]),
    ),
  });
}

/**
 * A checkout holding links to the real launchers, with `nix`, `docker`, `curl`, `bun` and `cargo`
 * standing in on PATH: no build, server or container is real.
 */
class ACheckout {
  readonly root = mkdtempSync(join(tmpdir(), "dev-scripts-"));
  private readonly stubs = join(this.root, "stub-bin");

  constructor() {
    for (const name of ["web-dev", "desktop-dev", "dev", "snapshot-mode", "dev.daemon.yaml",
      "dev.desktop.yaml", ".config", ".bazelversion", "bazel", "Cargo.toml", "packages"]) {
      symlinkSync(join(ROOT, name), join(this.root, name));
    }
    mkdirSync(join(this.root, "scripts"));
    for (const name of ["dev-livekit.sh", "dev-process.sh", "bazel-bins.sh", "bazel-stage-lib.sh", "bazel-run.sh", "bazel-package.sh"]) {
      symlinkSync(join(ROOT, "scripts", name), join(this.root, "scripts", name));
    }
    mkdirSync(this.stubs);
    // `nix develop … -c <command>` runs the command; every readiness probe answers 200.
    this.stub("nix", 'while [ $# -gt 0 ]; do if [ "$1" = "-c" ]; then shift; exec "$@"; fi; shift; done');
    this.stub("curl", "echo 200");
    for (const name of ["docker", "bun", "cargo"]) this.stub(name, `echo stub-${name} "$@"`);
  }

  /**
   * A copy of a launcher that finds its checkout by following its own links: a link would lead it
   * back to the real one.
   */
  copy(script: string) {
    copyFileSync(join(ROOT, script), join(this.root, script));
  }

  /** The path of a stand-in on this checkout's PATH. */
  standIn(name: string, body = `echo stub-${name} "$@"`) {
    this.stub(name, body);
    return join(this.stubs, name);
  }

  private stub(name: string, body: string) {
    writeFileSync(join(this.stubs, name), `#!/bin/sh\n${body}\n`);
    chmodSync(join(this.stubs, name), 0o755);
  }

  /** Run a launcher with nothing in its environment but what is given: no `USER` in particular. */
  run(script: string, args: string[], bazel: FakeBazel, env: Record<string, string> = {}) {
    const result = spawnSync("bash", [join(this.root, script), ...args], {
      cwd: this.root,
      env: { PATH: `${this.stubs}:${process.env.PATH}`, HOME: this.root, ...bazel.env, ...env },
      encoding: "utf8",
      timeout: 60_000,
    });
    return { status: result.status, output: `${result.stdout}${result.stderr}` };
  }

  has(path: string) {
    return existsSync(join(this.root, path));
  }

  read(path: string) {
    return readFileSync(join(this.root, path), "utf8");
  }

  discard() {
    rmSync(this.root, { recursive: true, force: true });
  }
}

let checkout: ACheckout | undefined;
const aCheckout = () => (checkout = new ACheckout());
afterEach(() => {
  checkout?.discard();
  checkout = undefined;
});

/** The labels the one Bazel build of a run asked for. */
const builtLabels = (bazel: FakeBazel) => bazel.callsOf("build").flat().filter((arg) => arg.startsWith("//")).sort();

const labelsOf = (rows: { label: string }[]) => rows.map(({ label }) => label).sort();

const SCRIPT_TIMEOUT = 60_000;

describe("./web-dev", () => {
  test("builds the daemon with Bazel, stages it in target/debug and starts it", () => {
    // Given
    const wt = aCheckout();
    const bazel = aBazelThatBuildsTheStack();

    // When
    const run = wt.run("web-dev", ["--headless"], bazel);

    // Then
    expect(run.output).toContain("stub-daemon");
    expect(builtLabels(bazel)).toEqual([DAEMON.label]);
    expect(wt.has("target/debug/tddy-daemon")).toBe(true);
  }, SCRIPT_TIMEOUT);

  test("starts with no USER in its environment, as the user running it", () => {
    // Given
    const wt = aCheckout();

    // When
    const run = wt.run("web-dev", ["--headless"], aBazelThatBuildsTheStack());

    // Then
    expect(run.output).not.toContain("unbound variable");
    expect(run.output).toContain(`os_user: "${THE_USER}"`);
  }, SCRIPT_TIMEOUT);

  test("--build asks one Bazel build for the daemon and the dev set", () => {
    // Given
    const wt = aCheckout();
    const bazel = aBazelThatBuildsTheStack();

    // When
    wt.run("web-dev", ["--build", "--headless"], bazel);

    // Then
    expect(bazel.callsOf("build")).toHaveLength(1);
    expect(builtLabels(bazel)).toEqual(labelsOf([DAEMON, ...rowsOfSet("dev")]));
  }, SCRIPT_TIMEOUT);

  test("BUILD_TARGETS takes a Cargo package for its binaries", () => {
    // Given
    const wt = aCheckout();
    const bazel = aBazelThatBuildsTheStack();

    // When
    wt.run("web-dev", ["--headless"], bazel, { BUILD_TARGETS: "tddy-daemon tddy-coder-cli" });

    // Then
    expect(builtLabels(bazel)).toEqual([
      "//packages/tddy-coder-cli:bin-tddy-coder",
      DAEMON.label,
    ]);
  }, SCRIPT_TIMEOUT);

  test("a failed build starts nothing", () => {
    // Given
    const wt = aCheckout();

    // When
    const run = wt.run("web-dev", ["--headless"], aBazelThatBuildsTheStack({ build: 1 }));

    // Then
    expect(run.status).toBe(1);
    expect(run.output).toContain("build failed");
    expect(run.output).not.toContain("stub-daemon");
  }, SCRIPT_TIMEOUT);
});

describe("./desktop-dev", () => {
  test("stages the dev set and the app binary in target/debug before it starts the app, with no USER", () => {
    // Given
    const wt = aCheckout();
    const bazel = aBazelThatBuildsTheStack();

    // When
    const run = wt.run("desktop-dev", [], bazel);

    // Then
    expect(run.status).toBe(0);
    expect(builtLabels(bazel)).toEqual(
      labelsOf([...rowsOfSet("dev"), DESKTOP_APP].filter(
        (row, index, rows) => rows.findIndex(({ label }) => label === row.label) === index,
      )),
    );
    expect(
      [...rowsOfSet("dev"), DESKTOP_APP].filter(({ name }) => !wt.has(`target/debug/${name}`)),
    ).toEqual([]);
    expect(wt.read("users.yaml")).toContain(`os_user: "${THE_USER}"`);
  }, SCRIPT_TIMEOUT);

  test("in snapshot mode it starts nothing: the development app is a Bazel build no snapshot carries", () => {
    // Given: the worktree switched on (`./snapshot-mode on` records the SHA in the marker).
    const wt = aCheckout();
    mkdirSync(join(wt.root, ".tddy"));
    writeFileSync(join(wt.root, ".tddy", "snapshot-mode"), "0123456789abcdef\n");
    const bazel = aBazelThatBuildsTheStack();

    // When
    const run = wt.run("desktop-dev", [], bazel);

    // Then: refused before Vite or the app is started, with what to do instead.
    expect(run.status).toBe(1);
    expect(run.output).toContain("snapshot");
    expect(run.output).toContain("Bazel");
    expect(run.output).not.toContain("Starting tddy-web Vite");
    expect(bazel.callsOf("build")).toEqual([]);
  }, SCRIPT_TIMEOUT);
});

const SANDBOX = ["tddy-sandbox-app", "tddy-tools", "tddy-sandbox-runner"];

/** A Bazel that builds the sandbox app, which says how it was started, and its two siblings. */
function aBazelThatBuildsTheSandbox(): FakeBazel {
  const rows = rowsOfSet("release").filter(({ name }) => SANDBOX.includes(name));
  const pathOf = (name: string) => `bazel-out/k8-fastbuild/bin/${name}`;
  return aFakeBazel({
    reports: Object.fromEntries(rows.map(({ name, label }) => [label, pathOf(name)])),
    built: Object.fromEntries(rows.map(({ name }) => [pathOf(name), '#!/bin/sh\necho started "$0" "$@"\n'])),
  });
}

describe("./claude-sandbox", () => {
  test.each([
    { profile: "debug", flags: [], bazelFlag: false },
    { profile: "release", flags: ["--release"], bazelFlag: true },
  ])("builds its three binaries with Bazel into target/$profile and starts the app", ({ profile, flags, bazelFlag }) => {
    // Given
    const wt = aCheckout();
    wt.copy("claude-sandbox");
    const bazel = aBazelThatBuildsTheSandbox();

    // When
    const run = wt.run("claude-sandbox", ["--claude-binary", wt.standIn("claude"), ...flags], bazel);

    // Then
    expect(run.output).toContain(`started ${realpathSync(wt.root)}/target/${profile}/tddy-sandbox-app --repo`);
    expect(bazel.callsOf("build")).toHaveLength(1);
    expect(bazel.callsOf("build")[0].includes("opt")).toBe(bazelFlag);
    expect(SANDBOX.filter((name) => !wt.has(`target/${profile}/${name}`))).toEqual([]);
  }, SCRIPT_TIMEOUT);
});

/** The files that tell their reader how to build a binary that is missing. */
const FILES_WITH_BUILD_HINTS = [
  "packages/tddy-web/cypress.config.ts",
  "packages/tddy-livekit-rpc-web/cypress.config.ts",
  "packages/tddy-web/cypress/scripts/run-auth-e2e.mjs",
  "packages/tddy-web/playwright/concurrent-sessions.pw.ts",
  "packages/tddy-web/cypress/e2e/terminal.cy.ts",
  "packages/tddy-web/cypress/e2e/terminal-rendering.cy.ts",
  "packages/tddy-web/cypress/e2e/terminal-large-segmented-echo.cy.ts",
  "packages/tddy-web/cypress/e2e/app-routing-daemon.cy.ts",
];

describe("the hint for a missing binary", () => {
  test.each(FILES_WITH_BUILD_HINTS)("in %s names no cargo command", (file) => {
    expect(readFileSync(join(ROOT, file), "utf8")).not.toMatch(/\bcargo (build|run)\b/);
  });

  test.each(FILES_WITH_BUILD_HINTS)("in %s names only binaries scripts/bazel-bins.sh can build", (file) => {
    // Given
    const table = readFileSync(join(ROOT, "bazel", "binaries.tsv"), "utf8");
    const buildable = [...table.matchAll(/^([^#\t\n]+)\t/gm)].map(([, name]) => name);

    // When
    const hinted = readFileSync(join(ROOT, file), "utf8")
      .split("\n")
      .filter((line) => line.includes("scripts/bazel-bins.sh"))
      .flatMap((line) => [...line.matchAll(/--bin ([\w/-]+)/g)].map(([, name]) => name));

    // Then
    expect(hinted.length).toBeGreaterThan(0);
    expect(hinted.filter((name) => !buildable.includes(name))).toEqual([]);
  });
});

describe("snapshot mode", () => {
  test("refuses a Bazel build of Rust, as it refuses a cargo one", () => {
    expect(codeOf("snapshot-mode")).toMatch(/wrapper_dir\/bazel/);
  });

  test("counts a changed Bazel file as a Rust change", () => {
    // When
    const paths = /^RUST_PATHS='([^']*)'/m.exec(codeOf("snapshot-mode"))?.[1].split(" ");

    // Then
    expect(paths).toEqual(expect.arrayContaining(["MODULE.bazel", "BUILD.bazel", "*.bzl"]));
  });
});
