import { describe, expect, test } from "bun:test";
import { spawnSync } from "node:child_process";
import { chmodSync, copyFileSync, existsSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";
import { aFakeBazel, type FakeBazel } from "./fixtures/fake-bazel";
import { git } from "./real-git";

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

/** A library and a build script, whose binary is `manual`, and a target this host cannot build. */
const A_LIBRARY = "//packages/tddy-core:tddy-core";
const A_MANUAL_TARGET = "//packages/tddy-rpc:tddy-rpc-build-script_";
const AN_INCOMPATIBLE_TARGET = "//packages/tddy-another-hosts:tddy-another-hosts";

/** A target as `cquery` reports it to the lint. */
const buildable = (label: string) => `@@${label} False`;
const incompatible = (label: string) => `@@${label} True`;
const THE_WORKSPACE = [buildable(A_LIBRARY), buildable(A_MANUAL_TARGET), incompatible(AN_INCOMPATIBLE_TARGET)];

/** A test file of a workspace member, one of the roots the run over everything hands to rustfmt. */
const A_TEST_ROOT = join(
  ROOT,
  "packages/tddy-core/tests",
  readdirSync(join(ROOT, "packages/tddy-core/tests")).filter((name) => name.endsWith(".rs")).sort()[0],
);

/** A Bazel that rejects every canary, as a lint that works does, and `violations` besides. */
const aBazelRejecting = (...violations: string[]) =>
  aBazelAnswering({ failing: [...LABELS, CANARY_SOURCE, ...violations] });

function aBazelAnswering({
  failing,
  says = {},
  finds = THE_WORKSPACE,
  sources = [],
  exits = {},
}: {
  failing: string[];
  says?: Record<string, string>;
  finds?: string[];
  sources?: string[];
  exits?: Record<string, number>;
}) {
  return aFakeBazel({
    failing,
    exits,
    says: { ...CANARY_FINDINGS, ...says },
    prints: {
      cquery: finds.map((target) => `${target}\n`).join(""),
      query: sources.map((source) => `${source}\n`).join(""),
    },
  });
}

function lint(bazel: FakeBazel, ...args: string[]) {
  return runLint(SCRIPT, bazel, args);
}

function runLint(script: string, bazel: FakeBazel, args: string[]) {
  const run = spawnSync("bash", [script, ...args], {
    cwd: ROOT,
    env: { PATH: process.env.PATH, HOME: process.env.HOME, ...bazel.env },
    encoding: "utf8",
  });
  return { status: run.status, stdout: run.stdout, stderr: run.stderr };
}

/** The builds that lint the workspace's targets, as opposed to one canary. */
const workspaceBuilds = (bazel: FakeBazel) => bazel.callsOf("build").filter((call) => call.includes(A_LIBRARY));

/** The query expression that chose what was linted. */
const queried = (bazel: FakeBazel) => bazel.callsOf("cquery")[0]?.[1] ?? "";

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

  test("--canaries proves that the lint can fail and lints nothing", () => {
    // Given
    const bazel = aBazelRejecting();

    // When
    const result = lint(bazel, "--canaries");

    // Then
    expect(result.status).toBe(0);
    expect(bazel.callsOf("build")).toHaveLength(LABELS.length);
    expect(workspaceBuilds(bazel)).toEqual([]);
  });

  test("--canaries fails when the lint accepts one", () => {
    expect(lint(aBazelAnswering({ failing: LABELS.slice(1) }), "--canaries").status).toBe(1);
  });

  test("names the targets this host cannot build and lints the others", () => {
    // Given
    const bazel = aBazelRejecting();

    // When
    const result = lint(bazel);

    // Then
    expect(result.stdout).toContain(AN_INCOMPATIBLE_TARGET);
    expect(workspaceBuilds(bazel)).toEqual([expect.not.arrayContaining([AN_INCOMPATIBLE_TARGET])]);
  });

  // Bazel skips an incompatible target named on the command line and reports success.
  test("fails when this host can build none of the targets asked for", () => {
    // Given
    const bazel = aBazelAnswering({ failing: [...LABELS, CANARY_SOURCE], finds: [incompatible(AN_INCOMPATIBLE_TARGET)] });

    // When
    const result = lint(bazel, "//packages/tddy-another-hosts/...");

    // Then
    expect(result.status).toBe(1);
    expect(result.stderr).toContain("nothing was linted");
  });

  test("fails when what was asked for holds no Rust target", () => {
    // Given
    const bazel = aBazelAnswering({ failing: [...LABELS, CANARY_SOURCE], finds: [] });

    // When
    const result = lint(bazel, "//bazel:all");

    // Then
    expect(result.status).toBe(1);
    expect(result.stderr).toContain("no Rust target in: //bazel:all");
  });

  test("fails when Bazel cannot list the targets, an unknown label for one", () => {
    // Given
    const bazel = aBazelAnswering({ failing: [...LABELS, CANARY_SOURCE], exits: { cquery: 7 } });

    // When
    const result = lint(bazel, "//packages/nothing:at-all");

    // Then
    expect(result.status).toBe(1);
    expect(result.stderr).toContain("could not list the Rust targets of: //packages/nothing:at-all");
  });

  test("fails when Bazel dies during the lint, whatever it had linted", () => {
    // Given: the canaries are rejected, then the build ends with Bazel's status for a crash
    const bazel = aBazelAnswering({ failing: [...LABELS, CANARY_SOURCE], exits: { build: 37 } });

    // When
    const result = lint(bazel);

    // Then
    expect(result.status).toBe(1);
  });

  test("a canary list that names no canary fails the run", () => {
    // Given: the script in a tree whose canaries.txt has lost its entries
    const tree = mkdtempSync(join(tmpdir(), "bazel-lint-"));
    for (const file of ["scripts/bazel-lint.sh", "scripts/bazel-run.sh", ".bazelversion"]) {
      mkdirSync(dirname(join(tree, file)), { recursive: true });
      copyFileSync(join(ROOT, file), join(tree, file));
    }
    mkdirSync(join(tree, "tools/lint-canary"), { recursive: true });
    writeFileSync(join(tree, "tools/lint-canary/canaries.txt"), "# nothing left\n");
    const bazel = aBazelRejecting();

    // When
    const result = runLint(join(tree, "scripts/bazel-lint.sh"), bazel, ["//packages/tddy-core/..."]);

    // Then
    expect(result.status).toBe(1);
    expect(result.stderr).toContain("names no canary");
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

  test("hands rustfmt every test, example, bench and build script the repository holds", () => {
    // Given
    const bazel = aBazelRejecting();
    const members = (Bun.TOML.parse(read("Cargo.toml")) as { workspace: { members: string[] } }).workspace.members;
    const isRootOfAMember = (path: string) =>
      members.some((member) => path.startsWith(`${member}/`) && /^((tests|examples|benches)\/[^/]+|build)\.rs$/.test(path.slice(member.length + 1)));
    const roots = git(["ls-files"], ROOT).split("\n").filter(isRootOfAMember);
    expect(roots.length).toBeGreaterThan(0);

    // When
    lint(bazel);

    // Then
    const formatted = new Set(bazel.callsOf("run").flat());
    expect(roots.filter((path) => !formatted.has(join(ROOT, path)))).toEqual([]);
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

  // Not the patterns asked for, which over tools/ would reach the canaries, and not what a target holds as data.
  test("--fix-format rewrites the sources of the targets it listed, with the toolchain's rustfmt", () => {
    // Given
    const bazel = aBazelAnswering({
      failing: [...LABELS, CANARY_SOURCE],
      sources: ["//packages/tddy-core:src/lib.rs", "//:build.rs"],
    });

    // When
    const result = lint(bazel, "--fix-format", "//tools/...");

    // Then
    expect(result.status).toBe(0);
    expect(bazel.callsOf("query")[0]?.[1]).toStartWith('kind("source file", labels(srcs, kind(');
    expect(bazel.callsOf("run")).toEqual([
      [
        "run",
        "@rules_rust//tools/upstream_wrapper:rustfmt",
        "--",
        "--edition",
        "2021",
        join(ROOT, "packages/tddy-core/src/lib.rs"),
        join(ROOT, "build.rs"),
      ],
    ]);
  });
});

/** The Rust files no Bazel target declares, as the `script` of a workspace derives them from its BUILD.bazel files. */
function uncoveredFiles(script = SCRIPT): string[] {
  const listed = runLint(script, aFakeBazel(), ["--list-uncovered"]);
  expect(listed.status).toBe(0);
  return listed.stdout.split("\n").filter((line) => line !== "");
}

/** The lint script of a workspace whose `members`, by default `packages/a` alone, each hold `files`. */
function theLintOfAMemberWith(files: Record<string, string>, members = ["packages/a"]): string {
  const tree = mkdtempSync(join(tmpdir(), "bazel-lint-"));
  const write = (path: string, text: string) => {
    mkdirSync(dirname(join(tree, path)), { recursive: true });
    writeFileSync(join(tree, path), text);
  };
  write("Cargo.toml", `members = [\n${members.map((member) => `    "${member}",\n`).join("")}]\n`);
  write("scripts/bazel-lint.sh", readFileSync(SCRIPT, "utf8"));
  for (const member of members) {
    for (const [path, text] of Object.entries(files)) write(`${member}/${path}`, text);
  }
  return join(tree, "scripts/bazel-lint.sh");
}

/** How many programs `script` starts to list the files clippy cannot see. */
function programsStartedToList(script: string): number {
  const bin = mkdtempSync(join(tmpdir(), "bazel-lint-bin-"));
  const started = join(bin, "started");
  writeFileSync(started, "");
  for (const program of ["awk", "cat", "grep", "sed", "sort", "tr"]) {
    const shim = join(bin, program);
    writeFileSync(shim, `#!/bin/sh\necho ${program} >> '${started}'\nexec '${Bun.which(program)}' "$@"\n`);
    chmodSync(shim, 0o755);
  }
  const bazel = aFakeBazel();
  const listed = runLint(script, { ...bazel, env: { ...bazel.env, PATH: `${bin}:${process.env.PATH}` } }, ["--list-uncovered"]);
  expect(listed.status).toBe(0);
  return readFileSync(started, "utf8").split("\n").length - 1;
}

describe("the files clippy cannot see", () => {
  test("are none", () => {
    expect(uncoveredFiles()).toEqual([]);
  });

  test("are a member's excluded tests, and an example or build script its BUILD.bazel does not name", () => {
    // Given
    const script = theLintOfAMemberWith({
      "BUILD.bazel": 'tddy_rust_crate(\n    name = "a",\n    excluded_tests = [\n        "tests/left_out.rs",\n    ],\n)\n',
      "tests/left_out.rs": "",
      "tests/on_bazel.rs": "",
      "examples/unnamed.rs": "",
      "build.rs": "",
    });

    // Then
    expect(uncoveredFiles(script).sort()).toEqual([
      "packages/a/build.rs",
      "packages/a/examples/unnamed.rs",
      "packages/a/tests/left_out.rs",
    ]);
  });

  // The workspace has almost 200 members. A few programs for each take seconds on a busy host.
  test("are found without starting a program for each member", () => {
    // Given
    const files = { "BUILD.bazel": 'tddy_rust_crate(\n    name = "a",\n)\n', "tests/on_bazel.rs": "", "build.rs": "" };
    const twenty = Array.from({ length: 20 }, (_, i) => `packages/m${i}`);

    // When
    const ofOne = programsStartedToList(theLintOfAMemberWith(files));
    const ofTwenty = programsStartedToList(theLintOfAMemberWith(files, twenty));

    // Then
    expect(ofOne).toBeGreaterThan(0);
    expect(ofTwenty).toBe(ofOne);
  });
});

describe("the canaries", () => {
  test("are each listed with the finding they must be rejected for", () => {
    // Given
    const declared = [...read("tools/lint-canary/BUILD.bazel").matchAll(/\("([a-z-]+)", "[a-z_]+\.rs"\)|name = "([a-z-]+)",\n/g)]
      .map((found) => `//tools/lint-canary:${found[1] ?? found[2]}`);

    // Then
    expect([...LABELS].sort()).toEqual(declared.sort());
  });
});

/** A crate's root file and the files of its modules, however deep, by path in the repository. */
function sourcesOf(root: string): string[] {
  const sources: string[] = [];
  const visit = (file: string, modulesIn: string) => {
    sources.push(file);
    for (const [, path, name] of read(file).matchAll(/^(?:#\[path = "([^"]+)"\]\s*)?(?:pub(?:\([^)]*\))? )?mod (\w+);/gm)) {
      const candidates = path ? [join(dirname(file), path)] : [join(modulesIn, `${name}.rs`), join(modulesIn, name, "mod.rs")];
      const found = candidates.find((candidate) => existsSync(join(ROOT, candidate)));
      if (!found) throw new Error(`${file}: no file for its module ${name}`);
      visit(found, path || found.endsWith("/mod.rs") ? dirname(found) : join(modulesIn, name));
    }
  };
  visit(root, dirname(root));
  return sources;
}

describe("what would leave a target unlinted", () => {
  const bazelFiles = () =>
    git(["ls-files", "*BUILD.bazel", "*.bzl"], ROOT)
      .split("\n")
      .filter((path) => path !== "");

  // rules_rust's clippy and rustfmt aspects skip a target with one of these tags, and say nothing.
  test("no target is tagged to be skipped by the lint aspects", () => {
    // Given
    const skippingTag = /["']no[-_]?(clippy|lint|rustfmt|format)["']/i;

    // Then
    expect(bazelFiles().filter((path) => skippingTag.test(read(path)))).toEqual([]);
  });

  test("a binary that holds tests, in its own file or in a module of it, has a target that compiles them", () => {
    // Given
    const untested: string[] = [];
    for (const file of bazelFiles().filter((path) => path.endsWith("BUILD.bazel"))) {
      const build = read(file);
      const named = /bin_unit_tests *= *\[([^\]]*)\]/.exec(build)?.[1] ?? "";
      for (const [, bins] of build.matchAll(/\bbins *= *\{([^}]*)\}/g)) {
        for (const [, name, source] of bins.matchAll(/"([^"]+)": *"([^"]+)"/g)) {
          const holdsTests = sourcesOf(join(dirname(file), source)).some((path) => /^\s*#\[cfg\((all\()?test\b/m.test(read(path)));
          if (holdsTests && !named.includes(`"${name}"`)) untested.push(`${dirname(file)}: ${name}`);
        }
      }
    }

    // Then
    expect(untested).toEqual([]);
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

describe("the Rust lint check", () => {
  type Job = { name?: string; steps?: { run?: string }[] };
  const jobs = () => (Bun.YAML.parse(read(".github/workflows/bazel.yml")) as { jobs: Record<string, Job> }).jobs;
  const commandsOf = (name: string) =>
    Object.values(jobs()).filter((job) => job.name === name).flatMap((job) => job.steps ?? []).map((step) => step.run ?? "").join("\n");

  test("finds what the lint downloads in the cache master saves", () => {
    // When
    const fetch = commandsOf("Bazel cache");

    // Then
    expect(fetch).toMatch(/build --nobuild .*--config=lint --config=format/);
    expect(fetch).toContain("@rules_rust//tools/upstream_wrapper:rustfmt");
  });
});
