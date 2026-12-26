/**
 * Snapshot-only worktree mode — the decisions behind `./snapshot-mode on|off`
 * (docs/dev/1-WIP/2026-12-13-snapshot-only-mode.md, #snapshot-only 1/3).
 *
 * This module is the published decision surface: pure functions over injected inputs, unit-tested
 * by `scripts/snapshot-mode.test.ts`. The shell side (`./snapshot-mode`, and the guards it lends
 * `./dev`, `./test`, `./release`, `./web-dev`, `./desktop-dev`) states the same approved texts —
 * the unit suite cross-checks the two against each other, so they cannot drift apart.
 *
 * The end-to-end seams (`--snapshot-dir`/`--sha` on `./snapshot-mode on`,
 * `TDDY_SNAPSHOT_CACHE_ROOT`, `TDDY_SNAPSHOT_PLATFORM`/`TDDY_SNAPSHOT_ARCH`,
 * `TDDY_SNAPSHOT_ANCESTOR_SHA`) exist so no test needs the network; production derives the
 * ancestor from git and the snapshot from the newest green-master release.
 */

import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";

export type SnapshotMode = { sha: string };

export type SnapshotTarget =
  | { triple: string; asset: string }
  | { localBuild: string };

export type GuardDecision = { allow: true } | { allow: false; error: string };

export type SkewVerdict = "ok" | "warn-newer" | "fail-drift";

/** The one way out every refusal names. */
const WAY_OUT = "Run ./snapshot-mode off to build Rust.";

/** The one way out every build-local ask names: the operator runs it, it is never automatic. */
const BUILD_LOCAL_WAY_OUT =
  "Run ./snapshot-mode build-local to build the snapshot set with ./release into the local cache, or decline to stay in full mode.";

/** The exit-2 ask when no usable snapshot exists and a local release build could make one. */
export function localBuildAsk(subject: string): string {
  return `snapshot-only mode: ${subject}. ${BUILD_LOCAL_WAY_OUT}`;
}

/** The approved refusal text for a Rust build attempted in snapshot mode. */
export function snapshotGuardError(sha: string): string {
  return `snapshot-only mode: Rust builds are disabled in this worktree (snapshot ${sha}). ${WAY_OUT}`;
}

/** Read `.tddy/snapshot-mode` in `worktreeRoot`; null when the worktree is not in snapshot mode. */
export function readSnapshotMode(worktreeRoot: string): SnapshotMode | null {
  const marker = join(worktreeRoot, ".tddy", "snapshot-mode");
  if (!existsSync(marker)) {
    return null;
  }
  const sha = readFileSync(marker, "utf8").split("\n")[0]?.trim() ?? "";
  return sha === "" ? null : { sha };
}

/** Map a host to its snapshot asset; macOS has none, so it needs a local release build. */
export function snapshotTarget(platform: string, arch: string): SnapshotTarget {
  if (platform === "darwin") {
    return { localBuild: localBuildAsk("no CI snapshot is published for darwin") };
  }
  if (platform !== "linux") {
    throw new Error(`snapshot-mode: unsupported platform: ${platform}`);
  }
  let triple: string;
  if (arch === "x64") {
    triple = "x86_64-unknown-linux-gnu";
  } else if (arch === "arm64") {
    triple = "aarch64-unknown-linux-gnu";
  } else {
    throw new Error(`snapshot-mode: unsupported architecture on linux: ${arch}`);
  }
  return { triple, asset: `tddy-snapshot-${triple}.tar.gz` };
}

/** Per-host cache directory for one snapshot SHA. */
export function snapshotCacheDir(home: string, sha: string): string {
  return `${home}/.cache/tddy/snapshots/${sha}`;
}

/** Commands that compile Rust and are therefore refused in snapshot mode. */
function isRustBuild(command: string): boolean {
  if (/^(cargo|bazel|bazelisk)(\s|$)/.test(command)) {
    return true;
  }
  // The scripts' own build entries, as `./test`, `./verify`, `./release` and `./web-dev --build` run them.
  return [
    "./test",
    "test",
    "./verify",
    "verify",
    "./release",
    "release",
    "./web-dev --build",
    "web-dev --build",
  ].includes(command);
}

/** Decide whether `command` may run in a worktree whose snapshot mode is `mode`. */
export function guardDecision(mode: SnapshotMode | null, command: string): GuardDecision {
  if (mode === null || !isRustBuild(command)) {
    return { allow: true };
  }
  return { allow: false, error: snapshotGuardError(mode.sha) };
}

/** Classify snapshot/base skew; proto or generated-code drift always fails. */
export function skewVerdict(
  snapshotIsNewerThanBase: boolean,
  protoDrift: boolean,
): SkewVerdict {
  if (protoDrift) {
    return "fail-drift";
  }
  return snapshotIsNewerThanBase ? "warn-newer" : "ok";
}
