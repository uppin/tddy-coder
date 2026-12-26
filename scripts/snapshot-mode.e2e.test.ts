import { afterEach, describe, expect, test } from "bun:test";
import { createHash } from "node:crypto";
import {
  chmodSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

/**
 * End-to-end snapshot-mode script tests (#snapshot-only 1/2, operator 6e revision).
 * Plan: docs/dev/1-WIP/2026-12-13-snapshot-only-mode.md
 *
 * Each test builds a temporary worktree holding symlinks to the real repo scripts, a
 * fixture snapshot directory (fake binaries plus a real SHA256SUMS, no network), and
 * stub `nix`/`cargo`/`bun`/`docker` on PATH so no real build or daemon ever runs.
 */

const REPO_ROOT = join(import.meta.dir, "..");
const SHA = "833f543a1c0ffee0000000000000000000000000";
const GUARD_ERROR = `snapshot-only mode: Rust builds are disabled in this worktree (snapshot ${SHA}). Run ./snapshot-mode off to build Rust.`;
const DARWIN_ASK =
  "snapshot-only mode: no CI snapshot is published for darwin. Run ./snapshot-mode build-local to build the snapshot set with ./release into the local cache, or decline to stay in full mode.";

const sha256 = (text: string) => createHash("sha256").update(text).digest("hex");

class ASnapshotWorktree {
  readonly root = mkdtempSync(join(tmpdir(), "snapshot-mode-"));
  readonly fixture = join(this.root, "fixture-snapshot");
  readonly cacheRoot = join(this.root, "cache");
  readonly stubBin = join(this.root, "stub-bin");

  constructor() {
    // The real scripts, reached through symlinks so the tests exercise repo code.
    for (const name of ["snapshot-mode", "dev", "test", "verify", "release", "web-dev", "desktop-dev"]) {
      symlinkSync(join(REPO_ROOT, name), join(this.root, name));
    }
    mkdirSync(join(this.root, "scripts"), { recursive: true });
    for (const name of [
      "snapshot-mode.ts",
      "bazel-test.sh",
      "bazel-bins.sh",
      "bazel-run.sh",
      "dev-livekit.sh",
      "dev-process.sh",
      "ssh-exec-test-fixture.sh",
    ]) {
      symlinkSync(join(REPO_ROOT, "scripts", name), join(this.root, "scripts", name));
    }
    // A fixture snapshot: fake binaries whose bodies name themselves, plus checksums.
    mkdirSync(join(this.fixture, "examples"), { recursive: true });
    const bodies: Record<string, string> = {
      "tddy-daemon": "#!/bin/sh\necho fixture-tddy-daemon\n",
      "tddy-coder": "#!/bin/sh\necho fixture-tddy-coder\n",
      "examples/echo_server": "#!/bin/sh\necho fixture-echo_server\n",
    };
    const sums: string[] = [];
    for (const [name, body] of Object.entries(bodies)) {
      writeFileSync(join(this.fixture, name), body);
      chmodSync(join(this.fixture, name), 0o755);
      sums.push(`${sha256(body)}  ${name}`);
    }
    writeFileSync(join(this.fixture, "SHA256SUMS"), `${sums.join("\n")}\n`);
    // Stub toolchain: `nix` execs whatever follows -c; the rest succeed silently.
    mkdirSync(this.stubBin, { recursive: true });
    this.stub("nix", '#!/bin/sh\nwhile [ $# -gt 0 ]; do if [ "$1" = "-c" ]; then shift; exec "$@"; fi; shift; done\n');
    this.stub("cargo", "#!/bin/sh\necho stub-cargo \"$@\"\n");
    this.stub("bazel", "#!/bin/sh\necho stub-bazel \"$@\"\n");
    this.stub("bun", "#!/bin/sh\necho stub-bun \"$@\"\n");
    this.stub("docker", "#!/bin/sh\necho stub-docker \"$@\"\n");
    // The readiness probes (LiveKit container, daemon /api/config) must answer without network
    // or real servers: curl always reports 200, so a started stub binary is treated as ready and
    // the run ends on the binary's own exit instead of a poll timeout.
    this.stub("curl", "#!/bin/sh\necho 200\n");
    // The repo files a real worktree always carries and ./web-dev reads: the daemon config it
    // renders for the run, and the LiveKit image its container start names.
    symlinkSync(join(REPO_ROOT, "dev.daemon.yaml"), join(this.root, "dev.daemon.yaml"));
    symlinkSync(join(REPO_ROOT, ".config"), join(this.root, ".config"));
  }

  private stub(name: string, body: string): void {
    writeFileSync(join(this.stubBin, name), body);
    chmodSync(join(this.stubBin, name), 0o755);
  }

  private env(extra: Record<string, string> = {}): Record<string, string> {
    return {
      ...process.env,
      PATH: `${this.stubBin}:${process.env.PATH ?? ""}`,
      TDDY_SNAPSHOT_CACHE_ROOT: this.cacheRoot,
      ...extra,
    } as Record<string, string>;
  }

  run(args: string[], extraEnv: Record<string, string> = {}): { exitCode: number; output: string } {
    const result = Bun.spawnSync({
      cmd: ["timeout", "30", "bash", ...args],
      cwd: this.root,
      env: this.env(extraEnv),
    });
    return {
      exitCode: result.exitCode,
      output: `${result.stdout.toString()}${result.stderr.toString()}`,
    };
  }

  snapshotOn(extraEnv: Record<string, string> = {}): { exitCode: number; output: string } {
    return this.run(
      ["./snapshot-mode", "on", "--snapshot-dir", this.fixture, "--sha", SHA],
      extraEnv,
    );
  }

  markerPath(): string {
    return join(this.root, ".tddy", "snapshot-mode");
  }

  discard(): void {
    rmSync(this.root, { recursive: true, force: true });
  }
}

let worktree: ASnapshotWorktree | undefined;
const aSnapshotWorktree = () => {
  worktree = new ASnapshotWorktree();
  return worktree;
};

afterEach(() => {
  worktree?.discard();
  worktree = undefined;
});

const SCRIPT_TIMEOUT = 60_000;

describe("snapshot-mode on and off", () => {
  test("on writes the worktree marker with the snapshot SHA and off removes it", () => {
    // Given
    const wt = aSnapshotWorktree();
    // When
    const on = wt.snapshotOn();
    // Then
    expect(on.exitCode).toBe(0);
    expect(existsSync(wt.markerPath())).toBe(true);
    expect(readFileSync(wt.markerPath(), "utf8")).toContain(SHA);
    // When
    const off = wt.run(["./snapshot-mode", "off"]);
    // Then
    expect(off.exitCode).toBe(0);
    expect(existsSync(wt.markerPath())).toBe(false);
  }, SCRIPT_TIMEOUT);
});

describe("the Rust-build refusal", () => {
  test("the cargo wrapper inside the ./dev shell refuses with exactly the approved error", () => {
    // Given
    const wt = aSnapshotWorktree();
    wt.snapshotOn();
    // When
    const refused = wt.run(["./dev", "cargo", "build", "-p", "tddy-web"]);
    // Then
    expect(refused.exitCode).not.toBe(0);
    expect(refused.output).toContain(GUARD_ERROR);
  }, SCRIPT_TIMEOUT);

  test.each(["cargo", "bazel", "bazelisk"])(
    "the %s wrapper the ./dev shell puts on PATH refuses with exactly the approved error",
    (tool) => {
      // Given
      const wt = aSnapshotWorktree();
      wt.snapshotOn();
      // When a build that something else in the shell starts finds the tool on PATH
      const refused = wt.run(["./dev", "bash", "-c", `${tool} build //packages/tddy-web`]);
      // Then
      expect(refused.exitCode).not.toBe(0);
      expect(refused.output).toContain(GUARD_ERROR);
    },
    SCRIPT_TIMEOUT,
  );

  test("./dev bazel test refuses with exactly the approved error", () => {
    // Given
    const wt = aSnapshotWorktree();
    wt.snapshotOn();
    // When
    const refused = wt.run(["./dev", "bazel", "test", "//..."]);
    // Then
    expect(refused.exitCode).not.toBe(0);
    expect(refused.output).toContain(GUARD_ERROR);
  }, SCRIPT_TIMEOUT);

  test("./verify, which builds through scripts/bazel-run.sh, refuses with exactly the approved error", () => {
    // Given
    const wt = aSnapshotWorktree();
    wt.snapshotOn();
    // When
    const refused = wt.run(["./verify"]);
    // Then
    expect(refused.exitCode).not.toBe(0);
    expect(refused.output).toContain(GUARD_ERROR);
  }, SCRIPT_TIMEOUT);

  test("./test refuses with exactly the approved error", () => {
    // Given
    const wt = aSnapshotWorktree();
    wt.snapshotOn();
    // When
    const refused = wt.run(["./test", "-p", "tddy-web"]);
    // Then
    expect(refused.exitCode).not.toBe(0);
    expect(refused.output).toContain(GUARD_ERROR);
  }, SCRIPT_TIMEOUT);

  test("./web-dev --build refuses with exactly the approved error", () => {
    // Given
    const wt = aSnapshotWorktree();
    wt.snapshotOn();
    // When
    const refused = wt.run(["./web-dev", "--build", "--headless"]);
    // Then
    expect(refused.exitCode).not.toBe(0);
    expect(refused.output).toContain(GUARD_ERROR);
  }, SCRIPT_TIMEOUT);

  test("./release refuses with exactly the approved error", () => {
    // Given
    const wt = aSnapshotWorktree();
    wt.snapshotOn();
    // When
    const refused = wt.run(["./release"]);
    // Then
    expect(refused.exitCode).not.toBe(0);
    expect(refused.output).toContain(GUARD_ERROR);
  }, SCRIPT_TIMEOUT);

  test("without the marker the guard path does not refuse (stub cargo, no real build)", () => {
    // Given a worktree with no marker; stub cargo proves the build path was reached
    const wt = aSnapshotWorktree();
    // When
    const allowed = wt.run(["./dev", "cargo", "build", "-p", "tddy-web"]);
    // Then
    expect(allowed.output).not.toContain("snapshot-only mode: Rust builds are disabled");
    expect(allowed.output).toContain("stub-cargo");
  }, SCRIPT_TIMEOUT);
});

describe("launcher binary resolution", () => {
  test("a launcher resolves its binaries from TDDY_WORKSPACE_BIN_DIR, not target/", () => {
    // Given
    const wt = aSnapshotWorktree();
    wt.snapshotOn();
    // When ./web-dev starts its daemon in snapshot mode (fixture binaries exit at once;
    // the assertion is on which binary path the launcher resolved, not on it staying up)
    const launched = wt.run(["./web-dev", "--headless"]);
    // Then the fixture cache supplied the daemon and no target/ path was used
    expect(launched.output).toContain("fixture-tddy-daemon");
    expect(launched.output).toContain(wt.cacheRoot);
    expect(launched.output).not.toContain(join("target", "debug", "tddy-daemon"));
  }, SCRIPT_TIMEOUT);
});

describe("stacked PRs and build-local on Linux", () => {
  test("on linux with Rust changes on the stack base, on exits 2 asking for build-local", () => {
    // Given a linux worktree whose stack base (parent commit) carries Rust changes
    const wt = aSnapshotWorktree();
    // When
    const stopped = wt.run(["./snapshot-mode", "on"], {
      TDDY_SNAPSHOT_ANCESTOR_SHA: SHA,
    });
    // Then it exits 2 with exactly the build-local ask and switches nothing on
    expect(stopped.exitCode).toBe(2);
    expect(stopped.output.trim()).toBe(
      `snapshot-only mode: the master snapshot does not contain the Rust changes on ${SHA}. Run ./snapshot-mode build-local to build the snapshot set with ./release into the local cache, or decline to stay in full mode.`,
    );
    expect(existsSync(wt.markerPath())).toBe(false);
  }, SCRIPT_TIMEOUT);
});

describe("macOS", () => {
  test("on with no cached snapshot stops and asks for a local release build", () => {
    // Given a darwin host whose per-host cache is empty
    const wt = aSnapshotWorktree();
    // When
    const stopped = wt.run(["./snapshot-mode", "on"], {
      TDDY_SNAPSHOT_PLATFORM: "darwin",
      TDDY_SNAPSHOT_ARCH: "arm64",
    });
    // Then it exits 2 with exactly the approved ask and switches nothing on
    expect(stopped.exitCode).toBe(2);
    expect(stopped.output.trim()).toBe(DARWIN_ASK);
    expect(existsSync(wt.markerPath())).toBe(false);
  }, SCRIPT_TIMEOUT);

  test("a populated local cache is then used on darwin exactly like a CI snapshot", () => {
    // Given the fixture snapshot standing in for a `build-local` result in the cache
    const wt = aSnapshotWorktree();
    // When
    const on = wt.snapshotOn({ TDDY_SNAPSHOT_PLATFORM: "darwin", TDDY_SNAPSHOT_ARCH: "arm64" });
    // Then
    expect(on.exitCode).toBe(0);
    expect(existsSync(wt.markerPath())).toBe(true);
    expect(readFileSync(wt.markerPath(), "utf8")).toContain(SHA);
  }, SCRIPT_TIMEOUT);
});
