import { describe, expect, test } from "bun:test";
import { spawnSync } from "node:child_process";
import { chmodSync, existsSync, mkdtempSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { acceptanceLines, excludedUnder } from "./fixtures/acceptance-lists";
import { aFakeBazel, type FakeBazel } from "./fixtures/fake-bazel";

/** The LiveKit suites run under Bazel against one server, not one container per test. */

const ROOT = join(import.meta.dir, "..");
const SCRIPT = join(import.meta.dir, "bazel-livekit.sh");
const SUITE = "//packages/tddy-livekit-testkit:nonhermetic-test-livekit_testkit_integration";
const RUNNING_SERVER = "ws://127.0.0.1:17880";

/** A `docker` that records its commands, and a `curl` that finds every server up. */
function aHostWithDocker(options: { rmFails?: boolean } = {}) {
  const dir = mkdtempSync(join(tmpdir(), "docker-"));
  const log = join(dir, "calls");
  const rmBody = options.rmFails
    ? `echo "Error response from daemon: cannot remove container: driver failure" >&2\nexit 1`
    : `echo "$*" >> '${log}'`;
  writeFileSync(join(dir, "docker"), `#!/bin/bash\ncase "$1" in\n  rm) ${rmBody} ;;\n  create) echo "$*" >> '${log}'; echo deadbeefcafe ;;\n  *) echo "$*" >> '${log}' ;;\nesac\n`);
  writeFileSync(join(dir, "curl"), "#!/bin/bash\nexit 0\n");
  chmodSync(join(dir, "docker"), 0o755);
  chmodSync(join(dir, "curl"), 0o755);
  return {
    path: `${dir}:${process.env.PATH}`,
    dockerCalls: () => (existsSync(log) ? readFileSync(log, "utf8").trim().split("\n") : []),
  };
}

function runSuite(bazel: FakeBazel, host: ReturnType<typeof aHostWithDocker>, env: Record<string, string> = {}) {
  const result = spawnSync("bash", [SCRIPT, SUITE], {
    cwd: ROOT,
    env: { PATH: host.path, HOME: process.env.HOME, ...bazel.env, ...env },
    encoding: "utf8",
  });
  return { status: result.status, stderr: result.stderr };
}

describe("bazel-livekit.sh", () => {
  test("uses a running server and leaves it running", () => {
    // Given
    const bazel = aFakeBazel();
    const host = aHostWithDocker();

    // When
    const { status } = runSuite(bazel, host, { LIVEKIT_TESTKIT_WS_URL: RUNNING_SERVER });

    // Then
    expect(status).toBe(0);
    expect(bazel.callsOf("test")).toEqual([
      expect.arrayContaining([
        "--config=livekit",
        `--test_env=LIVEKIT_TESTKIT_WS_URL=${RUNNING_SERVER}`,
        SUITE,
      ]),
    ]);
    expect(host.dockerCalls()).toEqual([]);
  });

  test("hands options on to Bazel, before the tests it names", () => {
    // Given
    const bazel = aFakeBazel();
    const { status } = spawnSync("bash", [SCRIPT, "--compilation_mode=opt", SUITE], {
      cwd: ROOT,
      env: { PATH: process.env.PATH, HOME: process.env.HOME, ...bazel.env, LIVEKIT_TESTKIT_WS_URL: RUNNING_SERVER },
    });

    // Then
    const [call] = bazel.callsOf("test");
    expect(status).toBe(0);
    expect(call.slice(call.indexOf("--"))).toEqual(["--", SUITE]);
    expect(call.slice(0, call.indexOf("--"))).toContain("--compilation_mode=opt");
  });

  test("starts a server when none is named, and stops it afterwards", () => {
    // Given
    const bazel = aFakeBazel();
    const host = aHostWithDocker();

    // When
    const { status } = runSuite(bazel, host);

    // Then
    expect(status).toBe(0);
    expect(bazel.callsOf("test").flat()).toContainEqual(
      expect.stringMatching(/^--test_env=LIVEKIT_TESTKIT_WS_URL=ws:\/\/127\.0\.0\.1:\d+$/),
    );
    expect(host.dockerCalls()[0]).toStartWith("create ");
    expect(host.dockerCalls().at(-1)).toBe("rm -f deadbeefcafe");
  });

  test("stops the server it started when a test fails, and returns the failure", () => {
    // Given
    const bazel = aFakeBazel({ failing: [SUITE] });
    const host = aHostWithDocker();

    // When
    const { status } = runSuite(bazel, host);

    // Then
    expect(status).toBe(1);
    expect(host.dockerCalls().at(-1)).toBe("rm -f deadbeefcafe");
  });

  test("says when stopping the server it started failed, removes its temporary file, and still returns the run's failure", () => {
    // Given
    const bazel = aFakeBazel({ failing: [SUITE] });
    const host = aHostWithDocker({ rmFails: true });
    const tmp = mkdtempSync(join(tmpdir(), "bazel-livekit-tmp-"));

    // When
    const { status, stderr } = runSuite(bazel, host, { TMPDIR: tmp });

    // Then
    expect(status).toBe(1);
    expect(stderr).toContain("stopping the server it started failed");
    expect(readdirSync(tmp)).toEqual([]);
  });
});

describe("the LiveKit suites", () => {
  /** Every `livekit` test of the acceptance lists, once: a test may be in more than one list. */
  const livekitSuites = () => [
    ...new Set(
      acceptanceLines()
        .filter(([directive, tag]) => directive === "nonhermetic-test" && tag === "livekit")
        .map(([, , label]) => label),
    ),
  ];

  test("are not left out of Bazel", () => {
    expect(
      excludedUnder(
        "packages/tddy-daemon",
        "packages/tddy-livekit-compat-tests",
        "packages/tddy-livekit-testkit",
        "packages/tddy-session-lifecycle/whole",
        "packages/tddy-worktree-service/whole/wiring-tests/tests/real_git_interop.rs",
        "packages/tddy-worktree-service/whole/wiring-tests/tests/remote_git_livekit_acceptance.rs",
      ),
    ).toEqual([]);
  });

  test("are all 36 of them `livekit` tests", () => {
    expect(livekitSuites()).toHaveLength(36);
  });

  test("and no other suite are selected by the check's default, so every suite runs in one place", () => {
    // Given the script's default selection — every `livekit` test of the acceptance lists —
    // which the script itself runs when no label is named.
    const script = readFileSync(join(ROOT, "scripts", "bazel-livekit.sh"), "utf8");
    expect(script).toContain(`awk '$1 == "nonhermetic-test" && $2 == "livekit" { print $3 }' "$ROOT"/bazel/acceptance/*.txt`);

    // When that selection runs over the acceptance lists.
    const selected = spawnSync(
      "bash",
      ["-c", `awk '$1 == "nonhermetic-test" && $2 == "livekit" { print $3 }' "${ROOT}"/bazel/acceptance/*.txt | sort -u`],
      { cwd: ROOT, encoding: "utf8" },
    ).stdout.trim().split("\n");

    // Then it names exactly the 36 suites — no guard suite that needs no server, and no suite of
    // another package that a bare name would sweep in.
    expect(selected.sort()).toEqual(livekitSuites().sort());
  });
});

describe("the job behind the Rust LiveKit e2e tests check", () => {
  test("runs the changed tests through bazel-changed.ts, which hands them to bazel-livekit.sh, and no cargo", () => {
    // Given
    const { jobs } = Bun.YAML.parse(readFileSync(join(ROOT, ".github/workflows/bazel.yml"), "utf8")) as {
      jobs: Record<string, { name?: string; steps?: { run?: string }[] }>;
    };

    // When
    const tests = Object.values(jobs).find((job) => job.name === "Test changed Rust code with LiveKit");
    const commands = (tests?.steps ?? []).map((step) => step.run ?? "").join("\n");

    // Then
    expect(commands).toContain("scripts/bazel-changed.ts test --livekit");
    expect(commands).not.toContain("cargo");
  });
});
