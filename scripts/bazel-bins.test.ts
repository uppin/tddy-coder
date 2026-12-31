import { describe, expect, test } from "bun:test";
import { spawnSync } from "node:child_process";
import { existsSync, lstatSync, mkdtempSync, readdirSync, readFileSync, statSync, symlinkSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { aFakeBazel, type FakeBazel } from "./fixtures/fake-bazel";

/**
 * `scripts/bazel-bins.sh` builds binaries with Bazel and stages them under their Cargo names, so
 * `./install`, `publish.sh`, the launchers and the fixtures keep reading target/<profile>.
 */

const ROOT = join(import.meta.dir, "..");
const SCRIPT = join(import.meta.dir, "bazel-bins.sh");

const ASKPASS = "//packages/tddy-askpass:bin-tddy-askpass";
const TOOLS = "//packages/tddy-tools-cli:tddy-tools-cli";
const ECHO_SERVER = "//packages/tddy-livekit-compat-tests:example-echo_server";

/** A Bazel whose build of `label → output path` succeeds; each file holds its own label. */
function aBazelThatBuilds(outputs: Record<string, string>): FakeBazel {
  const targets = Object.entries(outputs);
  return aFakeBazel({
    reports: outputs,
    built: Object.fromEntries(targets.map(([label, path]) => [path, label])),
  });
}

function stage(bazel: FakeBazel, args: string[], out = mkdtempSync(join(tmpdir(), "bazel-bins-"))) {
  const run = spawnSync("bash", [SCRIPT, ...args, "--out", out], {
    cwd: ROOT,
    env: { PATH: process.env.PATH, HOME: process.env.HOME, ...bazel.env },
    encoding: "utf8",
  });
  const staged = readdirSync(out, { recursive: true, withFileTypes: true })
    .filter((entry) => !entry.isDirectory())
    .map((entry) => join(entry.parentPath, entry.name).slice(out.length + 1))
    .sort();
  return { status: run.status, stderr: run.stderr, out, staged };
}

/** The names `bazel/binaries.tsv` puts in `set`. */
function namesInSet(set: string): string[] {
  return readFileSync(join(ROOT, "bazel", "binaries.tsv"), "utf8")
    .split("\n")
    .filter((line) => line !== "" && !line.startsWith("#"))
    .map((line) => line.split("\t"))
    .filter(([, , sets]) => sets.split(",").includes(set))
    .map(([name]) => name)
    .sort();
}

/** The binaries `./install --systemd` ships, read from the script itself. */
function whatInstallShips(): string[] {
  const list = /^INSTALLED_BINARIES=\(([^)]*)\)/m.exec(readFileSync(join(ROOT, "install"), "utf8"));
  return ["tddy-supervisor", ...(list?.[1] ?? "").split(/\s+/)].sort();
}

describe("bazel-bins.sh", () => {
  test("a release build compiles with -c opt and stages each binary under its Cargo name", () => {
    // Given
    const bazel = aBazelThatBuilds({
      [ASKPASS]: "bazel-out/k8-opt/bin/packages/tddy-askpass/bin-tddy-askpass",
      [TOOLS]: "bazel-out/k8-opt/bin/packages/tddy-tools-cli/tddy-tools-cli",
    });

    // When
    const result = stage(bazel, ["--profile", "release", "--bin", "tddy-askpass", "--bin", "tddy-tools"]);

    // Then
    expect(result.status).toBe(0);
    // one Bazel call in all: the paths come from the build's own output, not from a cquery or an info
    expect(bazel.calls().map((call) => call[0])).toEqual(["build"]);
    expect(bazel.callsOf("build")[0]).toEqual(expect.arrayContaining(["-c", "opt", ASKPASS, TOOLS]));
    expect(bazel.callsOf("build")[0].some((arg) => /^--show_result=\d{4,}$/.test(arg))).toBe(true);
    expect(result.staged).toEqual(["tddy-askpass", "tddy-tools"]);
    expect(readFileSync(join(result.out, "tddy-tools"), "utf8")).toBe(TOOLS);
  });

  test("a debug build does not optimise", () => {
    // Given
    const bazel = aBazelThatBuilds({ [ASKPASS]: "bazel-out/k8-fastbuild/bin/packages/tddy-askpass/bin-tddy-askpass" });

    // When
    const result = stage(bazel, ["--profile", "debug", "--bin", "tddy-askpass"]);

    // Then
    expect(result.status).toBe(0);
    expect(bazel.callsOf("build")[0]).not.toContain("opt");
  });

  test("an example is staged under examples/", () => {
    // Given
    const bazel = aBazelThatBuilds({
      [ECHO_SERVER]: "bazel-out/k8-fastbuild/bin/packages/tddy-livekit-compat-tests/example-echo_server",
    });

    // When
    const result = stage(bazel, ["--profile", "debug", "--bin", "examples/echo_server"]);

    // Then
    expect(result.staged).toEqual(["examples/echo_server"]);
  });

  test("a staged binary is a writable, executable file of its own, not a link into Bazel's output", () => {
    // Given
    const bazel = aBazelThatBuilds({ [ASKPASS]: "bazel-out/k8-fastbuild/bin/packages/tddy-askpass/bin-tddy-askpass" });

    // When
    const result = stage(bazel, ["--profile", "debug", "--bin", "tddy-askpass"]);

    // Then
    expect(result.status).toBe(0);
    const staged = lstatSync(join(result.out, "tddy-askpass"));
    expect(staged.isSymbolicLink()).toBe(false);
    expect(staged.mode & 0o777).toBe(0o755);
  });

  test("a set nobody defined is refused before Bazel runs", () => {
    // Given
    const bazel = aFakeBazel();

    // When
    const result = stage(bazel, ["--profile", "debug", "--set", "everything"]);

    // Then
    expect(result.status).toBe(2);
    expect(result.stderr).toContain("everything");
    expect(bazel.calls()).toEqual([]);
  });

  test("a binary nobody listed is refused before Bazel runs", () => {
    // Given
    const bazel = aFakeBazel();

    // When
    const result = stage(bazel, ["--profile", "debug", "--bin", "tddy-nonesuch"]);

    // Then
    expect(result.status).toBe(2);
    expect(result.stderr).toContain("tddy-nonesuch");
    expect(bazel.calls()).toEqual([]);
  });

  test("a failed build stages nothing and fails", () => {
    // Given
    const bazel = aFakeBazel({ exits: { build: 1 } });

    // When
    const result = stage(bazel, ["--profile", "debug", "--bin", "tddy-askpass"]);

    // Then
    expect(result.status).toBe(1);
    expect(result.staged).toEqual([]);
  });

  test("a binary Bazel reports but did not write fails the run and is named", () => {
    // Given
    const bazel = aFakeBazel({ reports: { [ASKPASS]: "bazel-out/k8-fastbuild/bin/gone" } });

    // When
    const result = stage(bazel, ["--profile", "debug", "--bin", "tddy-askpass"]);

    // Then
    expect(result.status).toBe(1);
    expect(result.stderr).toContain("tddy-askpass");
  });
});

describe("bazel-bins.sh with --web-dist", () => {
  const WEB = "//packages/tddy-web:dist";
  const WEB_OUT = "bazel-out/k8-opt/bin/packages/tddy-web/dist";
  const ASKPASS_OUT = "bazel-out/k8-opt/bin/packages/tddy-askpass/bin-tddy-askpass";

  test("builds the bundle in the same one Bazel call and stages it beside the binaries", () => {
    // Given
    const bazel = aFakeBazel({
      reports: { [ASKPASS]: ASKPASS_OUT, [WEB]: WEB_OUT },
      built: { [ASKPASS_OUT]: ASKPASS, [`${WEB_OUT}/index.html`]: "<html></html>", [`${WEB_OUT}/assets/a.js`]: "1" },
    });
    const web = join(mkdtempSync(join(tmpdir(), "bazel-bins-web-")), "dist");

    // When
    const result = stage(bazel, ["--profile", "release", "--bin", "tddy-askpass", "--web-dist", web]);

    // Then
    expect(result.status).toBe(0);
    expect(bazel.calls().map((call) => call[0])).toEqual(["build"]);
    expect(bazel.callsOf("build")[0]).toEqual(expect.arrayContaining(["-c", "opt", ASKPASS, WEB]));
    expect(result.staged).toEqual(["tddy-askpass"]);
    expect(readFileSync(join(web, "assets/a.js"), "utf8")).toBe("1");
  });

  test("a label Bazel reports no path for stages nothing, binaries or bundle, and is named", () => {
    // Given the bundle was reported and the binary was not
    const bazel = aFakeBazel({
      reports: { [WEB]: WEB_OUT },
      built: { [`${WEB_OUT}/index.html`]: "<html></html>" },
    });
    const web = join(mkdtempSync(join(tmpdir(), "bazel-bins-web-")), "dist");

    // When
    const result = stage(bazel, ["--profile", "release", "--bin", "tddy-askpass", "--web-dist", web]);

    // Then
    expect(result.status).toBe(1);
    expect(result.stderr).toContain(ASKPASS);
    expect(result.staged).toEqual([]);
    expect(existsSync(web)).toBe(false);
  });

  test("a bundle Bazel reports no path for stages no binary either, and is named", () => {
    // Given
    const bazel = aFakeBazel({ reports: { [ASKPASS]: ASKPASS_OUT }, built: { [ASKPASS_OUT]: ASKPASS } });
    const web = join(mkdtempSync(join(tmpdir(), "bazel-bins-web-")), "dist");

    // When
    const result = stage(bazel, ["--profile", "release", "--bin", "tddy-askpass", "--web-dist", web]);

    // Then
    expect(result.status).toBe(1);
    expect(result.stderr).toContain(WEB);
    expect(result.staged).toEqual([]);
  });
});

describe("the paths of a real `bazel build --show_result` (scripts/bazel-stage-lib.sh)", () => {
  const SAMPLE = join(import.meta.dir, "fixtures", "bazel-show-result.txt");
  const pathOf = (label: string) =>
    spawnSync("bash", ["-c", `source "${join(import.meta.dir, "bazel-stage-lib.sh")}"; built_path "${SAMPLE}" "${label}"`], {
      encoding: "utf8",
    }).stdout.trim();

  test("finds each target's output in a sample captured from the pinned Bazel", () => {
    expect(pathOf("//packages/tddy-askpass:bin-tddy-askpass")).toEndWith(
      "/bazel-out/darwin_arm64-opt/bin/packages/tddy-askpass/bin-tddy-askpass",
    );
    expect(pathOf("//packages/tddy-web:dist")).toEndWith("/bin/packages/tddy-web/dist");
  });

  test("prints nothing for a label the build did not report, never a neighbour's path", () => {
    expect(pathOf("//packages/tddy-coder-cli:bin")).toBe("");
    expect(pathOf("//packages/tddy-tools-cli:tddy-tools-cli")).toBe("");
  });
});

describe("bazel-bins.sh over what is already staged", () => {
  const ASKPASS_OUTPUT = "bazel-out/k8-fastbuild/bin/packages/tddy-askpass/bin-tddy-askpass";
  const ONE_BINARY = ["--profile", "debug", "--bin", "tddy-askpass"];

  test("leaves an unchanged binary's file alone, so a process started from it still has its path", () => {
    // Given
    const bazel = aBazelThatBuilds({ [ASKPASS]: ASKPASS_OUTPUT });
    const first = stage(bazel, ONE_BINARY);
    const inode = statSync(join(first.out, "tddy-askpass")).ino;

    // When
    const second = stage(bazel, ONE_BINARY, first.out);

    // Then
    expect(second.status).toBe(0);
    expect(statSync(join(first.out, "tddy-askpass")).ino).toBe(inode);
  });

  test("replaces a binary that changed", () => {
    // Given
    const out = mkdtempSync(join(tmpdir(), "bazel-bins-"));
    writeFileSync(join(out, "tddy-askpass"), "an older build", { mode: 0o755 });

    // When
    stage(aBazelThatBuilds({ [ASKPASS]: ASKPASS_OUTPUT }), ONE_BINARY, out);

    // Then
    expect(readFileSync(join(out, "tddy-askpass"), "utf8")).toBe(ASKPASS);
  });

  test("copies through a file of its own, not one another run may be writing", () => {
    // Given
    const out = mkdtempSync(join(tmpdir(), "bazel-bins-"));
    const anotherRuns = join(mkdtempSync(join(tmpdir(), "bazel-bins-other-")), "half-written");
    writeFileSync(anotherRuns, "another run's copy");
    symlinkSync(anotherRuns, join(out, "tddy-askpass.staging"));

    // When
    stage(aBazelThatBuilds({ [ASKPASS]: ASKPASS_OUTPUT }), ONE_BINARY, out);

    // Then
    expect(readFileSync(anotherRuns, "utf8")).toBe("another run's copy");
  });
});

describe("bazel/binaries.tsv", () => {
  test("the dist set is exactly what install ships, plus the supervisor", () => {
    // When
    const dist = namesInSet("dist");

    // Then
    expect(dist).toEqual(whatInstallShips());
  });

  test("./release builds everything ./install then looks for in target/release", () => {
    // Given
    const release = namesInSet("release");

    // When
    const unbuilt = whatInstallShips().filter((name) => !release.includes(name));

    // Then
    expect(unbuilt).toEqual([]);
  });
});
