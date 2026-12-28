import { describe, expect, test } from "bun:test";
import { spawn, spawnSync } from "node:child_process";
import { chmodSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { aSharedDocker, type SharedDocker } from "./fixtures/shared-docker";

/** Several sessions run the LiveKit suites on one host at the same time. None may touch another's server. */

const SERVER_SCRIPT = join(import.meta.dir, "livekit-ci-server.sh");
const SUITE_SCRIPT = join(import.meta.dir, "bazel-livekit.sh");

/** One session's use of `livekit-ci-server.sh`, with an environment file of its own. */
function aRun(docker: SharedDocker) {
  const environment = join(mkdtempSync(join(tmpdir(), "livekit-run-")), "env");
  writeFileSync(environment, "");
  const script = (command: string) => {
    const { status, stderr } = spawnSync("bash", [SERVER_SCRIPT, command], {
      env: { PATH: `${docker.bin}:${process.env.PATH}`, GITHUB_ENV: environment, LIVEKIT_CI_READY_TIMEOUT_SECS: "1" },
      encoding: "utf8",
    });
    return { status, stderr };
  };
  return {
    start: () => script("start"),
    stop: () => script("stop"),
    port: () => readFileSync(environment, "utf8").match(/^LIVEKIT_TESTKIT_WS_URL=ws:\/\/127\.0\.0\.1:(\d+)$/m)?.[1],
  };
}

describe("two servers on one host", () => {
  test("start side by side, each on ports of its own", () => {
    // Given
    const docker = aSharedDocker();
    const [mine, theirs] = [aRun(docker), aRun(docker)];

    // When
    const statuses = [mine.start().status, theirs.start().status];

    // Then
    expect(statuses).toEqual([0, 0]);
    expect(docker.running()).toHaveLength(2);
    expect(mine.port()).not.toBe(theirs.port());
  });

  test("are stopped one by one: a run stops its own and leaves the other running", () => {
    // Given
    const docker = aSharedDocker();
    const [mine, theirs] = [aRun(docker), aRun(docker)];
    theirs.start();
    const [theirServer] = docker.running();
    mine.start();

    // When
    const { status } = mine.stop();

    // Then
    expect(status).toBe(0);
    expect(docker.containers()).toEqual([theirServer]);
  });

  test("stopping a run that started nothing leaves the other's server alone", () => {
    // Given
    const docker = aSharedDocker();
    const theirs = aRun(docker);
    theirs.start();
    const before = docker.running();

    // When
    const { status } = aRun(docker).stop();

    // Then
    expect(status).toBe(0);
    expect(before).toHaveLength(1);
    expect(docker.running()).toEqual(before);
  });
});

describe("a port that is taken", () => {
  test("makes the start draw other ports, and leaves no container of the failed try behind", () => {
    // Given
    const docker = aSharedDocker();
    docker.refuseNextStart();
    const run = aRun(docker);

    // When
    const { status } = run.start();

    // Then
    expect(status).toBe(0);
    expect(docker.containers()).toHaveLength(1);
    expect(docker.portsOf(docker.running()[0])).toContain(run.port());
  });
});

/**
 * A Bazel whose tests take until the other run's have started too, and then until the file `waitsFor` is there. It fails when the
 * server it was given does not answer at the end.
 */
function aBazelThatOverlaps(docker: SharedDocker, meeting: string, name: string, options: { waitsFor?: string } = {}) {
  const launcher = join(mkdtempSync(join(tmpdir(), "overlapping-bazel-")), "bazel");
  writeFileSync(
    launcher,
    `#!/bin/bash
for a in "$@"; do case "$a" in --test_env=LIVEKIT_TESTKIT_WS_URL=ws://*) url="http://\${a##*ws://}" ;; esac; done
until_there() { for _ in $(seq 200); do [ -e "$1" ] && return; sleep 0.05; done; echo "$1 never came" >&2; exit 9; }
touch '${meeting}/${name}.testing'
until_there '${meeting}/a.testing'; until_there '${meeting}/b.testing'
${options.waitsFor ? `until_there '${meeting}/${options.waitsFor}'` : ":"}
'${join(docker.bin, "curl")}' "$url/" || { echo "the server is gone" >&2; exit 3; }
`,
  );
  chmodSync(launcher, 0o755);
  return launcher;
}

describe("two runs of bazel-livekit.sh at the same time", () => {
  test("both pass: the one that ends first does not take the other's server with it", async () => {
    // Given
    const docker = aSharedDocker();
    const meeting = mkdtempSync(join(tmpdir(), "meeting-"));
    const runSuites = (bazel: string) =>
      new Promise<{ status: number | null; stderr: string }>((done) => {
        let stderr = "";
        const run = spawn("bash", [SUITE_SCRIPT, "//packages/any:suite"], {
          env: { PATH: `${docker.bin}:${process.env.PATH}`, HOME: process.env.HOME, TDDY_BAZEL: bazel },
        });
        run.stderr.on("data", (text) => (stderr += text));
        run.on("close", (status) => done({ status, stderr }));
      });

    // When run `a` ends while `b` is still testing
    const long = runSuites(aBazelThatOverlaps(docker, meeting, "b", { waitsFor: "a.ended" }));
    const short = runSuites(aBazelThatOverlaps(docker, meeting, "a"));
    const first = await short;
    writeFileSync(join(meeting, "a.ended"), "");
    const second = await long;

    // Then
    expect({ first: first.status, second: second.status, stderr: first.status || second.status ? first.stderr + second.stderr : "" }).toEqual({
      first: 0,
      second: 0,
      stderr: "",
    });
    expect(docker.containers()).toEqual([]);
  }, 30_000);
});
