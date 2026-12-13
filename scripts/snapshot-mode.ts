/**
 * Snapshot-only worktree mode — the decisions behind `./snapshot-mode on|off`
 * (docs/dev/1-WIP/2026-12-13-snapshot-only-mode.md, #snapshot-only 1/2).
 *
 * Contract published in pass 2: signatures only. Bodies land in /green.
 */

export type SnapshotMode = { sha: string };

export type SnapshotTarget =
  | { triple: string; asset: string }
  | { localBuild: string };

export type GuardDecision = { allow: true } | { allow: false; error: string };

export type SkewVerdict = "ok" | "warn-newer" | "fail-drift";

/** The exit-2 ask when no usable snapshot exists and a local release build could make one. */
export function localBuildAsk(subject: string): string {
  throw new Error("TODO(n1): implement localBuildAsk");
}

/** The approved refusal text for a Rust build attempted in snapshot mode. */
export function snapshotGuardError(sha: string): string {
  throw new Error("TODO(n1): implement snapshotGuardError");
}

/** Read `.tddy/snapshot-mode` in `worktreeRoot`; null when the worktree is not in snapshot mode. */
export function readSnapshotMode(worktreeRoot: string): SnapshotMode | null {
  throw new Error("TODO(n1): implement readSnapshotMode");
}

/** Map a host to its snapshot asset; macOS has none, so it needs a local release build. */
export function snapshotTarget(platform: string, arch: string): SnapshotTarget {
  throw new Error("TODO(n1): implement snapshotTarget");
}

/** Per-host cache directory for one snapshot SHA. */
export function snapshotCacheDir(home: string, sha: string): string {
  throw new Error("TODO(n1): implement snapshotCacheDir");
}

/** Decide whether `command` may run in a worktree whose snapshot mode is `mode`. */
export function guardDecision(mode: SnapshotMode | null, command: string): GuardDecision {
  throw new Error("TODO(n1): implement guardDecision");
}

/** Classify snapshot/base skew; proto or generated-code drift always fails. */
export function skewVerdict(
  snapshotIsNewerThanBase: boolean,
  protoDrift: boolean,
): SkewVerdict {
  throw new Error("TODO(n1): implement skewVerdict");
}
