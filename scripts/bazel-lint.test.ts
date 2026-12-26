import { describe, expect, test } from "bun:test";
import { spawnSync } from "node:child_process";
import { readdirSync, readFileSync } from "node:fs";
import { join } from "node:path";
import { aFakeBazel, type FakeBazel } from "./fixtures/fake-bazel";

/**
 * `scripts/bazel-lint.sh` is the `Bazel lint` check: clippy and rustfmt over every Rust target, after
 * proving on known violations that the lint can see them.
 */

const ROOT = join(import.meta.dir, "..");
const SCRIPT = join(import.meta.dir, "bazel-lint.sh");
const read = (path: string) => readFileSync(join(ROOT, path), "utf8");

/** Each canary's label and the text of the one finding it must be rejected for. */
const CANARIES = read("tools/lint-canary/canaries.txt")
  .split("\n")
  .filter((line) => line.startsWith("//"))
  .map((line) => line.split("\t") as [string, string]);
const LABELS = CANARIES.map(([label]) => label);
const CANARY_SOURCE = join(ROOT, "tools/lint-canary/unformatted.rs");

/** The line a lint prints for the finding `text`. */
const findingOf = (text: string) => (text === "Diff in" ? "Diff in unformatted.rs:4:" : `error: ${text}`);

/** What a lint that works prints for each canary. */
const CANARY_FINDINGS: Record<string, string> = Object.fromEntries([
  ...CANARIES.map(([label, text]) => [label, findingOf(text)]),
  [CANARY_SOURCE, findingOf("Diff in")],
]);

/** A library and a build script, whose binary is `manual`: what `bazel query` finds. */
const A_LIBRARY = "//packages/tddy-core:tddy-core";
const A_MANUAL_TARGET = "//packages/tddy-rpc:tddy-rpc-build-script_";

/** A test file of a workspace member, one of the roots the run over everything hands to rustfmt. */
const A_TEST_ROOT = join(
  ROOT,
  "packages/tddy-core/tests",
  readdirSync(join(ROOT, "packages/tddy-core/tests")).filter((name) => name.endsWith(".rs")).sort()[0],
);

/** A Bazel that rejects every canary, as a lint that works does, and `violations` besides. */
const aBazelRejecting = (...violations: string[]) =>
  aBazelAnswering({ failing: [...LABELS, CANARY_SOURCE, ...violations] });

function aBazelAnswering({ failing, says = {} }: { failing: string[]; says?: Record<string, string> }) {
  return aFakeBazel({
    failing,
    says: { ...CANARY_FINDINGS, ...says },
    prints: { query: `${A_LIBRARY}\n${A_MANUAL_TARGET}\n` },
  });
}

function lint(bazel: FakeBazel, ...args: string[]) {
  const run = spawnSync("bash", [SCRIPT, ...args], {
    cwd: ROOT,
    env: { PATH: process.env.PATH, HOME: process.env.HOME, ...bazel.env },
    encoding: "utf8",
  });
  return { status: run.status, stdout: run.stdout, stderr: run.stderr };
}

/** The builds that lint the workspace's targets, as opposed to one canary. */
const workspaceBuilds = (bazel: FakeBazel) => bazel.callsOf("build").filter((call) => call.includes(A_LIBRARY));

/** The query expression that chose what was linted. */
const queried = (bazel: FakeBazel) => bazel.callsOf("query")[0]?.[1] ?? "";

describe("bazel-lint.sh", () => {
  test("lints and format-checks every Rust rule of the workspace in one build when none is named", () => {
    // Given
    const bazel = aBazelRejecting();

    // When
    const result = lint(bazel);

    // Then
    expect(result.status).toBe(0);
    expect(queried(bazel)).toContain("set(//...)");
    expect(workspaceBuilds(bazel)).toEqual([expect.arrayContaining(["--config=lint", "--config=format"])]);
  });

  test("lints a manual target, which a wildcard build would skip, and leaves out only the canaries", () => {
    // Given
    const bazel = aBazelRejecting();

    // When
    lint(bazel);

    // Then
    expect(workspaceBuilds(bazel)).toEqual([expect.arrayContaining([A_MANUAL_TARGET])]);
    expect(queried(bazel)).toContain(`except set(${LABELS.join(" ")} )`);
    expect(queried(bazel)).not.toContain("manual");
  });

  test("lints only the targets it is given", () => {
    // Given
    const bazel = aBazelRejecting();

    // When
    const result = lint(bazel, "//packages/tddy-core/...");

    // Then
    expect(result.status).toBe(0);
    expect(queried(bazel)).toContain("set(//packages/tddy-core/...)");
  });

  test("a finding fails the run", () => {
    // Given
    const bazel = aBazelRejecting(A_LIBRARY);

    // When
    const result = lint(bazel);

    // Then
    expect(result.status).toBe(1);
  });

  test("a canary the lint accepts fails the run, is named, and nothing else is linted", () => {
    // Given
    const blind = LABELS[0];
    const bazel = aBazelAnswering({ failing: [...LABELS.slice(1), CANARY_SOURCE] });

    // When
    const result = lint(bazel);

    // Then
    expect(result.status).toBe(1);
    expect(result.stderr).toContain(blind);
    expect(workspaceBuilds(bazel)).toEqual([]);
  });

  test("a canary rejected for something other than its violation fails the run", () => {
    // Given
    const broken = LABELS[0];
    const bazel = aBazelAnswering({
      failing: [...LABELS, CANARY_SOURCE],
      says: { [broken]: "error: could not find `Cargo.toml`" },
    });

    // When
    const result = lint(bazel);

    // Then
    expect(result.status).toBe(1);
    expect(result.stderr).toContain(broken);
    expect(workspaceBuilds(bazel)).toEqual([]);
  });

  test("a canary with a second finding besides its own fails the run", () => {
    // Given
    const [noisy, finding] = CANARIES[0];
    const bazel = aBazelAnswering({
      failing: [...LABELS, CANARY_SOURCE],
      says: { [noisy]: `${findingOf(finding)}\nerror: unused variable: \`another\`` },
    });

    // When
    const result = lint(bazel);

    // Then
    expect(result.status).toBe(1);
    expect(result.stderr).toContain(noisy);
  });

  test("a badly formatted test fails the run over everything, whether or not a target declares it", () => {
    // Given
    const bazel = aBazelRejecting(A_TEST_ROOT);

    // When
    const result = lint(bazel);

    // Then
    expect(result.status).toBe(1);
  });

  test("hands rustfmt the roots in command lines short enough for bazel run to start", () => {
    // Given: `bazel run` passes a command line to the shell as one argument, of 128 KiB at most
    const bazel = aBazelRejecting();

    // When
    lint(bazel);

    // Then
    const lengths = bazel.callsOf("run").map((call) => call.join(" ").length);
    expect(Math.max(...lengths)).toBeLessThan(64 * 1024);
  });

  test("says how many Rust files clippy did not see", () => {
    // Given
    const bazel = aBazelRejecting();

    // When
    const result = lint(bazel);

    // Then
    expect(result.stdout).toContain(`did not see ${uncoveredFiles().length} Rust file(s)`);
  });

  test("--fix-format rewrites the sources with the toolchain's rustfmt", () => {
    // Given
    const bazel = aBazelRejecting();

    // When
    const result = lint(bazel, "--fix-format");

    // Then
    expect(result.status).toBe(0);
    expect(bazel.callsOf("run").flat()).toContain("@rules_rust//:rustfmt");
  });
});

/** The Rust files no Bazel target declares, as the script derives them from the BUILD.bazel files. */
function uncoveredFiles(): string[] {
  const bazel = aFakeBazel();
  const listed = lint(bazel, "--list-uncovered");
  expect(listed.status).toBe(0);
  return listed.stdout.split("\n").filter((line) => line !== "");
}

/**
 * How many files of each package the lint may still not see: each is an `excluded_tests` entry of its
 * BUILD.bazel. A number only falls: a change that gives a file a target lowers it here. A lower real
 * count passes, so that such a change is not red before the number follows, and is printed.
 * `#bazel-only-rust` drop-cargo needs none left.
 */
const MAY_STAY_UNCOVERED: Record<string, number> = {
  "tddy-code-restructuring": 58,
  "tddy-daemon": 7,
  "tddy-integration-tests": 3,
  "tddy-livekit-compat-tests": 25,
  "tddy-livekit-testkit": 1,
  "tddy-sandbox-testkit": 1,
  "tddy-session-lifecycle": 2,
  "tddy-session-worktree": 1,
  "tddy-subagent-worktree": 1,
  "tddy-tool-engine": 3,
  "tddy-vm-testkit": 1,
  "tddy-worktree-service": 2,
};

describe("the files clippy cannot see", () => {
  test("never grow in number, in any package", () => {
    // Given
    const counts: Record<string, number> = {};
    for (const file of uncoveredFiles()) {
      const pkg = file.split("/")[1];
      counts[pkg] = (counts[pkg] ?? 0) + 1;
    }

    // When
    const grown = Object.entries(counts).filter(([pkg, count]) => count > (MAY_STAY_UNCOVERED[pkg] ?? 0));
    for (const [pkg, ceiling] of Object.entries(MAY_STAY_UNCOVERED)) {
      const count = counts[pkg] ?? 0;
      if (count < ceiling) console.log(`MAY_STAY_UNCOVERED["${pkg}"] can fall from ${ceiling} to ${count}`);
    }

    // Then
    expect(grown).toEqual([]);
  });

  test("are found in a BUILD.bazel's excluded tests", () => {
    expect(uncoveredFiles()).toContain("packages/tddy-vm-testkit/tests/vm_library_acceptance.rs");
  });
});

describe(".bazelrc", () => {
  test("the lint config denies every clippy warning", () => {
    expect(read(".bazelrc")).toMatch(/^build:lint .*clippy_flags?=-Dwarnings/m);
  });

  // Without the output group an aspect's checks are never run and the build succeeds: #1376's miss.
  test.each([
    ["lint", "clippy_checks"],
    ["format", "rustfmt_checks"],
  ])("the %s config asks for the %s output group, without which nothing is checked", (config, group) => {
    expect(read(".bazelrc")).toMatch(new RegExp(`^build:${config} --output_groups=${group}$`, "m"));
  });
});

describe("the Bazel lint check", () => {
  type Job = { name?: string; needs?: string | string[]; steps?: { run?: string }[] };
  const jobs = () =>
    (Bun.YAML.parse(read(".github/workflows/bazel.yml")) as { jobs: Record<string, Job> }).jobs;
  const keyOf = (name: string) => Object.entries(jobs()).find(([, job]) => job.name === name)?.[0] ?? "";
  const commandsOf = (name: string) => (jobs()[keyOf(name)]?.steps ?? []).map((step) => step.run ?? "").join("\n");

  test("runs scripts/bazel-lint.sh over everything and no cargo", () => {
    // When
    const commands = commandsOf("Bazel lint");

    // Then
    expect(commands).toMatch(/^\s*scripts\/bazel-lint\.sh\s*$/m);
    expect(commands).not.toContain("cargo");
  });

  test("is counted by the closing Bazel check", () => {
    // When
    const needs = jobs()[keyOf("Bazel")]?.needs;

    // Then
    expect(needs).toContain(keyOf("Bazel lint"));
  });

  test("finds what the lint downloads in the cache master saves", () => {
    // When
    const fetch = commandsOf("Bazel cache");

    // Then
    expect(fetch).toMatch(/build --nobuild .*--config=lint --config=format/);
    expect(fetch).toContain("@rules_rust//tools/upstream_wrapper:rustfmt");
  });
});
