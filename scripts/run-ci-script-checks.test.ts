import { describe, expect, test } from "bun:test";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";

/**
 * `scripts/run-ci-script-checks.sh` runs the CI script tests and the generated-code check on a host without nix,
 * with the versions CI uses, installed from the private npm registry.
 */

const SCRIPT = join(import.meta.dir, "run-ci-script-checks.sh");
const PRIVATE_REGISTRY = "https://npm.private.example";
const LOCKED = {
  "@bufbuild/buf": "1.66.1",
  "@bufbuild/protobuf": "2.11.0",
  "@bufbuild/protoc-gen-es": "2.11.0",
  "@bufbuild/protoplugin": "2.11.0",
  "@typescript/vfs": "1.6.4",
  debug: "4.4.3",
  ms: "2.1.3",
  typescript: "5.4.5",
};

const hashOf = (spec: string) => `sha512-${Buffer.from(spec).toString("base64")}`;

/**
 * The bun that the registry gives. It writes down each install, and writes the lock of what it is asked for;
 * after the install, the real bun is in its place.
 */
const FAKE_BUN = `#!${process.execPath}
const { appendFileSync, mkdirSync, readFileSync, symlinkSync, unlinkSync, writeFileSync } = require("node:fs");
const args = process.argv.slice(2);
const { dependencies } = JSON.parse(readFileSync("package.json", "utf8"));
const settings = Bun.TOML.parse(readFileSync("bunfig.toml", "utf8")).install;
appendFileSync(process.env.INSTALLS, JSON.stringify({ args, dependencies, settings }) + "\\n");
if (args.includes("--lockfile-only")) {
  const lines = Object.entries(dependencies).map(([name, version]) => {
    const hash = "sha512-" + Buffer.from(process.env.TAMPERED === name ? "tampered" : name + "@" + version).toString("base64");
    const address = process.env.RESOLVED_FROM === undefined ? settings.registry + "/" + name + ".tgz" : process.env.RESOLVED_FROM;
    return "    " + JSON.stringify(name) + ": [" + JSON.stringify(name + "@" + version) + ", " + JSON.stringify(address) + ', { "bin": "x" }, ' + JSON.stringify(hash) + "],\\n";
  });
  writeFileSync("bun.lock", '{\\n  "packages": {\\n' + lines.join("\\n") + "  }\\n}\\n");
} else {
  mkdirSync("node_modules/.bin", { recursive: true });
  unlinkSync(process.argv[1]);
  symlinkSync(process.execPath, process.argv[1]);
}
`;

/** Gives the archive of that bun, whatever is asked for, and writes the address down. */
const FAKE_CURL = `#!/bin/bash
echo "\${@: -1}" >>"$DOWNLOADS"
while [ "$1" != "-o" ]; do shift; done
cp "$BUN_ARCHIVE" "$2"
`;

const sha512Of = (file: string) => `sha512-${createHash("sha512").update(readFileSync(file)).digest("base64")}`;

type Install = { args: string[]; dependencies: Record<string, string>; settings: { registry: string; scopes: Record<string, string> } };
type Run = { status: number | null; output: string };

class ACheckout {
  readonly root = mkdtempSync(join(tmpdir(), "script-checks-"));
  private readonly archive = join(this.root, "bun.tgz");
  private readonly home = mkdtempSync(join(tmpdir(), "script-checks-home-"));
  private readonly env: Record<string, string> = { LOCAL_REGISTRY_URL: PRIVATE_REGISTRY };
  private readonly listed: string[] = [];

  constructor() {
    this.file("bin/curl", FAKE_CURL);
    this.file("archive/package/bin/bun", FAKE_BUN);
    for (const program of ["bin/curl", "archive/package/bin/bun"]) chmodSync(join(this.root, program), 0o755);
    spawnSync("tar", ["-czf", this.archive, "-C", join(this.root, "archive"), "package"]);
    this.file(
      "bun.lock",
      Object.entries(LOCKED)
        .map(([name, version]) => `    "${name}": ["${name}@${version}", "", {}, "${hashOf(`${name}@${version}`)}"],\n`)
        .join(""),
    );
    this.file("scripts/generated-code.sh", 'echo "generated-code.sh $*"; exit "${DRIFT:-0}"\n');
    // The script as it is, except that the bun it pins is the one of this checkout.
    this.file("scripts/run-ci-script-checks.sh", readFileSync(SCRIPT, "utf8").replace(/BUN_HASH=sha512-\S+/g, `BUN_HASH=${sha512Of(this.archive)}`));
    this.withScriptTest("generated-code", { listed: false }).withScriptTest("always-listed");
  }

  with(name: string, value: string): this {
    this.env[name] = value;
    return this;
  }

  withScriptTest(name: string, { passes = true, listed = true } = {}): this {
    const ran = join(this.root, `${name}.ran`);
    this.file(
      `scripts/${name}.test.ts`,
      `import { expect, test } from "bun:test";
import { writeFileSync } from "node:fs";
test("${name} holds", () => { writeFileSync(${JSON.stringify(ran)}, ""); expect(${passes}).toBe(true); });\n`,
    );
    if (listed) this.listed.push(name);
    return this;
  }

  withNoScriptTest(): this {
    this.listed.length = 0;
    return this;
  }

  /** A script test whose bun is killed before it can report anything. */
  withScriptTestThatKillsItsRunner(name: string): this {
    this.withScriptTest(name);
    this.file(`scripts/${name}.test.ts`, "process.kill(process.ppid, 'SIGKILL'); process.kill(process.pid, 'SIGKILL');\n");
    return this;
  }

  withInstalledPackages(): this {
    mkdirSync(join(this.root, "node_modules"));
    return this;
  }

  ran = (name: string) => existsSync(join(this.root, `${name}.ran`));

  /** The registry gives another bun than the pinned one. */
  withAnotherBunInTheRegistry(): this {
    this.file("other.tgz", "another archive");
    return this.with("BUN_ARCHIVE", join(this.root, "other.tgz"));
  }

  downloads = () => this.linesOf("downloads");
  installs = () => this.linesOf("installs").map((line) => JSON.parse(line) as Install);

  private linesOf(file: string): string[] {
    const path = join(this.root, file);
    return existsSync(path) ? readFileSync(path, "utf8").trim().split("\n") : [];
  }

  check(...args: string[]): Run {
    const listed = this.listed.map((name) => `          ./scripts/${name}.test.ts\n`).join("");
    this.file(
      ".github/workflows/ci.yml",
      `jobs:\n  generated-code:\n    steps:\n      - name: CI script tests\n        run: >-\n          bun test --timeout 30000\n${listed}\n      - name: Generated code matches\n        run: bash scripts/generated-code.sh check\n`,
    );
    const result = spawnSync("bash", [join(this.root, "scripts/run-ci-script-checks.sh"), ...args], {
      cwd: tmpdir(),
      encoding: "utf8",
      env: {
        PATH: `${join(this.root, "bin")}:/usr/local/bin:/usr/bin:/bin:${process.env.PATH}`,
        HOME: this.home,
        BUN_ARCHIVE: this.archive,
        DOWNLOADS: join(this.root, "downloads"),
        INSTALLS: join(this.root, "installs"),
        ...this.env,
      },
    });
    return { status: result.status, output: result.stdout + result.stderr };
  }

  private file(path: string, content: string) {
    mkdirSync(dirname(join(this.root, path)), { recursive: true });
    writeFileSync(join(this.root, path), content);
  }
}

const aCheckout = () => new ACheckout();

describe("the CI job", () => {
  type Step = { uses?: string; run?: string; with?: Record<string, unknown> };
  const root = join(import.meta.dir, "..");
  const read = (path: string) => readFileSync(join(root, path), "utf8");
  const job = (Bun.YAML.parse(read(".github/workflows/ci.yml")) as { jobs: Record<string, { steps: Step[] }> }).jobs["generated-code"];
  const setup = (action: string) => job.steps.find((step) => step.uses?.startsWith(`${action}@`))?.with;

  test("needs no nix: it downloads none, and no step enters its shell", () => {
    expect(job.steps.filter(({ uses, run }) => uses?.includes("nix") || run?.includes("./dev"))).toEqual([]);
  });

  test("runs the bun version that Bazel's web tests and this script pin", () => {
    const pinned = [...new Set([...read("MODULE.bazel").matchAll(/bun\/releases\/download\/bun-v([0-9.]+)\//g)].map(([, version]) => version))];

    expect([setup("oven-sh/setup-bun")?.["bun-version"]]).toEqual(pinned);
    expect(read("scripts/run-ci-script-checks.sh")).toContain(`BUN_VERSION=${pinned[0]}\n`);
  });

  test("names the whole version of Node, which runs protoc-gen-es", () => {
    expect(setup("actions/setup-node")?.["node-version"]).toMatch(/^\d+\.\d+\.\d+$/);
  });
});

describe("the tools", () => {
  test("bun is the version CI runs", () => {
    // In CI this file runs on the bun the job installs, and everywhere else on the one the script installs.
    expect(readFileSync(SCRIPT, "utf8")).toContain(`BUN_VERSION=${Bun.version}\n`);
  });

  test("every other tool is installed at the version bun.lock names, from the private registry", () => {
    const checkout = aCheckout();

    const { status } = checkout.check();

    expect(status).toBe(0);
    expect(checkout.downloads()).toEqual([expect.stringMatching(new RegExp(`^${PRIVATE_REGISTRY}/@oven/bun-.*-${Bun.version}\\.tgz$`))]);
    const [resolved, installed] = checkout.installs();
    expect(resolved.dependencies).toEqual(LOCKED);
    expect(resolved.settings).toEqual({ registry: PRIVATE_REGISTRY, scopes: { "@bufbuild": PRIVATE_REGISTRY, "@typescript": PRIVATE_REGISTRY } });
    expect([resolved, installed].map(({ args }) => args)).toEqual([
      ["install", "--lockfile-only", "--ignore-scripts"],
      ["install", "--frozen-lockfile", "--ignore-scripts"],
    ]);
  });

  test("they are installed once", () => {
    const checkout = aCheckout();

    checkout.check();
    checkout.check();

    expect(checkout.downloads()).toHaveLength(1);
    expect(checkout.installs()).toHaveLength(2);
  });

  test.each(["https://registry.npmjs.org", "https://registry.npmjs.org/", "https://registry.yarnpkg.com"])(
    "the public registry %s is refused before anything is installed",
    (registry) => {
      const checkout = aCheckout().with("LOCAL_REGISTRY_URL", registry);

      const { status, output } = checkout.check();

      expect(status).toBe(2);
      expect(output).toContain("LOCAL_REGISTRY_URL");
      expect(checkout.downloads()).toEqual([]);
    },
  );

  test.each([
    ["https://registry.npmjs.org/debug.tgz", "registry.npmjs.org"],
    ["", "the public registry"],
  ])("a package resolved from %j is refused before it is installed, and stays refused", (address, named) => {
    const checkout = aCheckout().withScriptTest("one").with("RESOLVED_FROM", address);

    const runs = [checkout.check(), checkout.check()];

    expect(runs.map(({ status }) => status)).toEqual([2, 2]);
    expect(runs[0].output).toContain(`refused: debug resolved from ${address === "" ? "" : "https://"}${named}`);
    expect(checkout.installs().every(({ args }) => args.includes("--lockfile-only"))).toBe(true);
    expect(checkout.ran("one")).toBe(false);
  });

  test("a package with another hash than bun.lock names is refused, and stays refused", () => {
    const checkout = aCheckout().withScriptTest("one").with("TAMPERED", "@bufbuild/protoc-gen-es");

    const runs = [checkout.check(), checkout.check()];

    expect(runs.map(({ status }) => status)).toEqual([2, 2]);
    expect(runs[0].output).toContain("refused: @bufbuild/protoc-gen-es");
    expect(checkout.ran("one")).toBe(false);
  });

  test("a bun with another hash than the pinned one never runs", () => {
    const checkout = aCheckout().withScriptTest("one").withAnotherBunInTheRegistry();

    const runs = [checkout.check(), checkout.check()];

    expect(runs.map(({ status }) => status)).toEqual([2, 2]);
    expect(runs[0].output).toContain("refused: @oven/bun-");
    expect(checkout.installs()).toEqual([]);
    expect(checkout.ran("one")).toBe(false);
  });
});

describe("the checks", () => {
  test("the script tests of the CI step run, then the generated-code job's own", () => {
    const checkout = aCheckout().withScriptTest("one").withScriptTest("two").withScriptTest("not-in-ci", { listed: false });

    const { status, output } = checkout.check();

    expect(status).toBe(0);
    expect(["one", "two", "generated-code", "not-in-ci"].map(checkout.ran)).toEqual([true, true, true, false]);
    expect(output).toContain("generated-code.sh check");
  });

  test("a failing script test fails the run and is named, and the rest still run", () => {
    const checkout = aCheckout().withScriptTest("broken", { passes: false }).withScriptTest("sound");

    const { status, output } = checkout.check();

    expect(status).toBe(1);
    expect(output).toContain("FAILED ./scripts/broken.test.ts");
    expect(output).toContain("(fail) broken holds");
    expect(output).toContain("generated-code.sh check");
    expect(checkout.ran("sound")).toBe(true);
  });

  test("drift fails the run", () => {
    expect(aCheckout().with("DRIFT", "1").check().status).toBe(1);
  });

  test("a script test that ends without a result fails the run", () => {
    const checkout = aCheckout().withScriptTestThatKillsItsRunner("killer");

    const { status, output } = checkout.check();

    expect(status).toBe(1);
    expect(output).toContain("1 failed");
  });

  test.each([[[]], [["script-tests"]]])("a CI step without a single script test is an error, not a pass (arguments: %j)", (args) => {
    const { status, output } = aCheckout().withNoScriptTest().check(...args);

    expect(status).toBe(2);
    expect(output).toContain("CI script tests");
  });

  test.each([
    ["script-tests", [true, false]],
    ["generated-code", [false, true]],
  ])("%s runs that half alone", (half, expected) => {
    const checkout = aCheckout().withScriptTest("one");

    const { status } = checkout.check(half);

    expect(status).toBe(0);
    expect(["one", "generated-code"].map(checkout.ran)).toEqual(expected);
  });

  test("a half nobody defined is refused", () => {
    const checkout = aCheckout();

    expect(checkout.check("everything").status).toBe(2);
    expect(checkout.downloads()).toEqual([]);
  });
});

describe("vite-prebundle, which reads the installed packages", () => {
  test("is reported as not run without them", () => {
    const checkout = aCheckout().withScriptTest("one").withScriptTest("vite-prebundle", { passes: false });

    const { status, output } = checkout.check();

    expect(status).toBe(0);
    expect(output).toContain("NOT RUN ./scripts/vite-prebundle.test.ts");
    expect(checkout.ran("vite-prebundle")).toBe(false);
  });

  test("runs with them", () => {
    const checkout = aCheckout().withInstalledPackages().withScriptTest("vite-prebundle", { passes: false });

    expect(checkout.check().status).toBe(1);
  });
});
