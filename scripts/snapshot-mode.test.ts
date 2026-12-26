import { describe, expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import {
  guardDecision,
  localBuildAsk,
  readSnapshotMode,
  skewVerdict,
  snapshotCacheDir,
  snapshotGuardError,
  snapshotTarget,
} from "./snapshot-mode";

/**
 * Snapshot-only worktree mode decisions (#snapshot-only 1/3).
 * Plan: docs/dev/1-WIP/2026-12-13-snapshot-only-mode.md
 */

const SHA = "833f543a1c0ffee0000000000000000000000000";

/** A `NAME='...'` template from the shell half of the contract, `./snapshot-mode`. */
const shellTemplate = (name: string): string => {
  const text = readFileSync(join(import.meta.dir, "..", "snapshot-mode"), "utf8");
  const match = text.match(new RegExp(`^${name}='([^']*)'$`, "m"));
  if (!match) {
    throw new Error(`missing template ${name} in ./snapshot-mode`);
  }
  return match[1];
};

describe("the shell side states the same approved texts as this module", () => {
  test("the refusal the shell guards print matches snapshotGuardError", () => {
    // When / Then
    expect(shellTemplate("SNAPSHOT_MODE_GUARD_TEXT").replace("%s", SHA)).toBe(
      snapshotGuardError(SHA),
    );
  });

  test("the build-local ask the shell prints matches localBuildAsk", () => {
    // When / Then
    expect(shellTemplate("SNAPSHOT_MODE_LOCAL_BUILD_ASK").replace("%s", SHA)).toBe(
      localBuildAsk(`the master snapshot does not contain the Rust changes on ${SHA}`),
    );
  });

  test("the darwin ask the shell prints matches the target's localBuild ask", () => {
    // Given
    const target = snapshotTarget("darwin", "arm64");
    if (!("localBuild" in target)) {
      throw new Error("darwin must map to a localBuild ask");
    }
    // When / Then
    expect(shellTemplate("SNAPSHOT_MODE_DARWIN_ASK")).toBe(target.localBuild);
  });
});

describe("snapshotGuardError", () => {
  test("names the snapshot and the way out", () => {
    // When
    const error = snapshotGuardError(SHA);
    // Then
    expect(error).toBe(
      `snapshot-only mode: Rust builds are disabled in this worktree (snapshot ${SHA}). Run ./snapshot-mode off to build Rust.`,
    );
  });
});

describe("readSnapshotMode", () => {
  test("returns null for a worktree with no marker", () => {
    // Given a root that carries no .tddy/snapshot-mode marker
    // When / Then
    expect(readSnapshotMode("/nonexistent-worktree")).toBeNull();
  });
});

describe("snapshotTarget", () => {
  test("maps linux x86_64 to the x86_64 snapshot asset", () => {
    // When
    const target = snapshotTarget("linux", "x64");
    // Then
    expect(target).toEqual({
      triple: "x86_64-unknown-linux-gnu",
      asset: "tddy-snapshot-x86_64-unknown-linux-gnu.tar.gz",
    });
  });

  test("maps linux aarch64 to the aarch64 snapshot asset", () => {
    // When
    const target = snapshotTarget("linux", "arm64");
    // Then
    expect(target).toEqual({
      triple: "aarch64-unknown-linux-gnu",
      asset: "tddy-snapshot-aarch64-unknown-linux-gnu.tar.gz",
    });
  });

  test("asks for a local release build on darwin because no macOS snapshot asset exists", () => {
    // When
    const target = snapshotTarget("darwin", "arm64");
    // Then
    expect(target).toEqual({
      localBuild:
        "snapshot-only mode: no CI snapshot is published for darwin. Run ./snapshot-mode build-local to build the snapshot set with ./release into the local cache, or decline to stay in full mode.",
    });
  });
});

describe("localBuildAsk", () => {
  test("asks for a local build when the stack base carries Rust the master snapshot lacks", () => {
    // When
    const ask = localBuildAsk(
      `the master snapshot does not contain the Rust changes on ${SHA}`,
    );
    // Then
    expect(ask).toBe(
      `snapshot-only mode: the master snapshot does not contain the Rust changes on ${SHA}. Run ./snapshot-mode build-local to build the snapshot set with ./release into the local cache, or decline to stay in full mode.`,
    );
  });
});

describe("snapshotCacheDir", () => {
  test("is per-host and keyed by snapshot SHA", () => {
    // When
    const dir = snapshotCacheDir("/home/dev", SHA);
    // Then
    expect(dir).toBe(`/home/dev/.cache/tddy/snapshots/${SHA}`);
  });
});

describe("guardDecision", () => {
  test("refuses a cargo build in snapshot mode with the approved error", () => {
    // Given
    const mode = { sha: SHA };
    // When
    const decision = guardDecision(mode, "cargo build");
    // Then
    expect(decision).toEqual({ allow: false, error: snapshotGuardError(SHA) });
  });

  test.each(["bazel build //packages/tddy-core", "bazel test //...", "./verify"])(
    "refuses `%s` in snapshot mode, as it refuses a cargo build",
    (command) => {
      // Given
      const mode = { sha: SHA };
      // When
      const decision = guardDecision(mode, command);
      // Then
      expect(decision).toEqual({ allow: false, error: snapshotGuardError(SHA) });
    },
  );

  test("allows a cargo build with no marker", () => {
    // When
    const decision = guardDecision(null, "cargo build");
    // Then
    expect(decision).toEqual({ allow: true });
  });
});

describe("skewVerdict", () => {
  test("warns when the snapshot is newer than the worktree base", () => {
    // When / Then
    expect(skewVerdict(true, false)).toBe("warn-newer");
  });

  test("fails on proto or generated-code drift even when the snapshot is not newer", () => {
    // When / Then
    expect(skewVerdict(false, true)).toBe("fail-drift");
  });

  test("is ok when the snapshot matches the base and nothing drifted", () => {
    // When / Then
    expect(skewVerdict(false, false)).toBe("ok");
  });
});
