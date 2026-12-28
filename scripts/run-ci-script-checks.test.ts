import { describe, expect, test } from "bun:test";
import { spawnSync } from "node:child_process";
import { chmodSync, copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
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

/** An npm that installs what it is asked for, from the registry it is given, and writes down each call. */
const FAKE_NPM = `#!${process.execPath}
const { appendFileSync, mkdirSync, symlinkSync, writeFileSync } = require("node:fs");
const args = process.argv.slice(2);
appendFileSync(process.env.NPM_CALLS, JSON.stringify(args) + "\\n");
const prefix = args[args.indexOf("--prefix") + 1];
const registry = args.find((arg) => arg.startsWith("--registry=")).slice("--registry=".length);
const packages = {};
for (const spec of args.filter((arg) => /^@?[a-z][^=]*@[0-9]/.test(arg))) {
  const at = spec.lastIndexOf("@");
  const name = spec.slice(0, at);
  const hash = "sha512-" + Buffer.from(process.env.NPM_TAMPERS_WITH === name ? "tampered" : spec).toString("base64");
  packages["node_modules/" + name] = {
    version: spec.slice(at + 1),
    resolved: (process.env.NPM_REDIRECTS_TO || registry) + "/" + name + ".tgz",
    integrity: name.startsWith("@oven/") && process.env.NPM_TAMPERS_WITH !== name ? process.env.BUN_HASH : hash,
  };
  if (name.startsWith("@oven/")) {
    mkdirSync(prefix + "/node_modules/" + name + "/bin", { recursive: true });
    symlinkSync(process.execPath, prefix + "/node_modules/" + name + "/bin/bun");
  }
}
mkdirSync(prefix + "/node_modules/.bin", { recursive: true });
writeFileSync(prefix + "/package-lock.json", JSON.stringify({ packages }, null, 2));
`;

/** The hash the script expects of this platform's bun. */
function pinnedBunHash(): string {
  const platform = { "linux x64": "bun-linux-x64-baseline", "linux arm64": "bun-linux-aarch64", "darwin arm64": "bun-darwin-aarch64" }[
    `${process.platform} ${process.arch}`
  ];
  const line = readFileSync(SCRIPT, "utf8").split("\n").find((l) => l.includes(platform ?? "no bun for this platform") && l.includes("sha512-"));
  return line?.match(/sha512-[A-Za-z0-9+/=]+/)?.[0] ?? "";
}

type Run = { status: number | null; output: string };

class ACheckout {
  readonly root = mkdtempSync(join(tmpdir(), "script-checks-"));
  private readonly home = mkdtempSync(join(tmpdir(), "script-checks-home-"));
  private readonly env: Record<string, string> = { LOCAL_REGISTRY_URL: PRIVATE_REGISTRY };
  private readonly listed: string[] = [];

  constructor() {
    this.file("npm-bin/npm", FAKE_NPM);
    chmodSync(join(this.root, "npm-bin/npm"), 0o755);
    this.file(
      "bun.lock",
      Object.entries(LOCKED)
        .map(([name, version]) => `    "${name}": ["${name}@${version}", "", {}, "${hashOf(`${name}@${version}`)}"],\n`)
        .join(""),
    );
    this.file("scripts/generated-code.sh", 'echo "generated-code.sh $*"; exit "${DRIFT:-0}"\n');
    copyFileSync(SCRIPT, join(this.root, "scripts/run-ci-script-checks.sh"));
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

  installs(): string[][] {
    const calls = join(this.root, "npm-calls");
    return existsSync(calls) ? readFileSync(calls, "utf8").trim().split("\n").map((line) => JSON.parse(line)) : [];
  }

  check(...args: string[]): Run {
    const listed = this.listed.map((name) => `          ./scripts/${name}.test.ts\n`).join("");
    this.file(
      ".github/workflows/ci.yml",
      `jobs:\n  generated-code:\n    steps:\n      - name: CI script tests\n        run: >-\n          ./dev bun test --timeout 30000\n${listed}\n      - name: Generated code matches\n        run: ./dev bash scripts/generated-code.sh check\n`,
    );
    const result = spawnSync("bash", [join(this.root, "scripts/run-ci-script-checks.sh"), ...args], {
      cwd: tmpdir(),
      encoding: "utf8",
      env: {
        PATH: `${join(this.root, "npm-bin")}:/usr/local/bin:/usr/bin:/bin:${process.env.PATH}`,
        HOME: this.home,
        NPM_CALLS: join(this.root, "npm-calls"),
        BUN_HASH: pinnedBunHash(),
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

describe("the tools", () => {
  test("bun is the version CI runs", () => {
    // In CI this file runs on the bun of the nix shell, and everywhere else on the one the script installs.
    expect(readFileSync(SCRIPT, "utf8")).toContain(`BUN_VERSION=${Bun.version}\n`);
  });

  test("every other tool is installed at the version bun.lock names, from the private registry", () => {
    const checkout = aCheckout();

    const { status } = checkout.check();

    expect(status).toBe(0);
    const [install] = checkout.installs();
    expect(install).toEqual(expect.arrayContaining(Object.entries(LOCKED).map(([name, version]) => `${name}@${version}`)));
    expect(install).toEqual(
      expect.arrayContaining(["--ignore-scripts", ...["", "@bufbuild:", "@oven:", "@typescript:"].map((scope) => `--${scope}registry=${PRIVATE_REGISTRY}`)]),
    );
  });

  test("they are installed once", () => {
    const checkout = aCheckout();

    checkout.check();
    checkout.check();

    expect(checkout.installs()).toHaveLength(1);
  });

  test.each(["https://registry.npmjs.org", "https://registry.npmjs.org/", "https://registry.yarnpkg.com"])(
    "the public registry %s is refused before anything is installed",
    (registry) => {
      const checkout = aCheckout().with("LOCAL_REGISTRY_URL", registry);

      const { status, output } = checkout.check();

      expect(status).toBe(2);
      expect(output).toContain("LOCAL_REGISTRY_URL");
      expect(checkout.installs()).toEqual([]);
    },
  );

  test("a package that came from another registry is refused, and stays refused", () => {
    const checkout = aCheckout().withScriptTest("one").with("NPM_REDIRECTS_TO", "https://registry.npmjs.org");

    const runs = [checkout.check(), checkout.check()];

    expect(runs.map(({ status }) => status)).toEqual([2, 2]);
    expect(runs[0].output).toContain("registry.npmjs.org");
    expect(checkout.ran("one")).toBe(false);
  });

  test.each(["@bufbuild/protoc-gen-es", `@oven/${process.platform === "darwin" ? "bun-darwin-aarch64" : process.arch === "arm64" ? "bun-linux-aarch64" : "bun-linux-x64-baseline"}`])(
    "%s with another hash than the pinned one is refused, and stays refused",
    (name) => {
      const checkout = aCheckout().withScriptTest("one").with("NPM_TAMPERS_WITH", name);

      const runs = [checkout.check(), checkout.check()];

      expect(runs.map(({ status }) => status)).toEqual([2, 2]);
      expect(runs[0].output).toContain(name);
      expect(checkout.ran("one")).toBe(false);
    },
  );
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
    expect(checkout.installs()).toEqual([]);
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
