/**
 * Every decision the snapshot publisher (`.github/workflows/snapshot.yml`) makes, as pure functions.
 *
 * `snapshot.yml` runs on `workflow_run`, which GitHub always takes from the default branch — so the
 * workflow file cannot be exercised from a pull request. What it decides is therefore here, where
 * `scripts/snapshot-release.test.ts` can pin it, and the workflow only gathers inputs and acts.
 *
 * The release: tag and name `snapshot`, a pre-release, pointing at the newest master commit whose
 * gate is green. Asset names never contain the commit, so `/releases/download/snapshot/<asset>`
 * URLs stay stable.
 *
 * Plan: docs/dev/1-WIP/2026-12-04-snapshot-publish.md (#snapshot 3/4)
 */

export type Platform = { triple: string; debArch: string };

/** The Linux targets CI builds release binaries for. */
export const PLATFORMS: Platform[] = [
  { triple: "x86_64-unknown-linux-gnu", debArch: "amd64" },
  { triple: "aarch64-unknown-linux-gnu", debArch: "arm64" },
];

/** The `master` ruleset's required status checks (docs/dev/guides/ci.md § Making the checks required). */
export const REQUIRED_CHECKS: string[] = [];

/** The packaging checks a snapshot additionally needs: at least one `Snapshot package (<triple>)` per platform. */
export const SNAPSHOT_CHECKS: string[] = []; // later stack nodes add their own packaging checks here

/** Per platform `tddy-snapshot-<triple>.tar.gz` and `tddy-snapshot-<debArch>.deb`, then `tddy-web-snapshot.tar.gz` and `SHA256SUMS`. */
export function snapshotAssetNames(platforms: Platform[]): string[] {
  void platforms;
  throw new Error("snapshotAssetNames: not implemented");
}

/** `<crate version>~snapshot.<UTC yyyymmddHHMM>.<sha7>` — sorts below the release it precedes, and by build time. */
export function debVersion(crateVersion: string, builtAt: Date, sha: string): string {
  void crateVersion, builtAt, sha;
  throw new Error("debVersion: not implemented");
}

export type CheckRun = { name: string; status: string; conclusion: string | null };

export type PublishInput = {
  /** `github.event.workflow_run.event` — the event that started the finished run. */
  event: string;
  headBranch: string;
  /** `owner/name` of the repository the run's head commit came from. */
  headRepository: string;
  /** `owner/name` of this repository. */
  repository: string;
  sha: string;
  checkRuns: CheckRun[];
  /** The commit `snapshot` points at now, or null when no snapshot exists yet. */
  currentSnapshotSha: string | null;
  /** Whether `currentSnapshotSha` is an ancestor of `sha` (false when there is no current snapshot). */
  currentIsAncestor: boolean;
};

export type PublishDecision = { publish: true } | { publish: false; reason: string };

/** Publish only a push to this repository's master whose required and packaging checks all succeeded, and only forwards. */
export function publishDecision(input: PublishInput): PublishDecision {
  void input;
  throw new Error("publishDecision: not implemented");
}

/** `SHA256SUMS` content: `<sha256>  <name>` per line, as `sha256sum` prints it, newline-terminated. */
export function sha256sums(files: { name: string; sha256: string }[]): string {
  void files;
  throw new Error("sha256sums: not implemented");
}

/** The release body: commit, build time (UTC, ISO 8601), the glibc floor, the run, and every asset's checksum. */
export function renderReleaseNotes(input: {
  sha: string;
  builtAt: Date;
  glibcFloor: string;
  runUrl: string;
  checksums: { name: string; sha256: string }[];
}): string {
  void input;
  throw new Error("renderReleaseNotes: not implemented");
}

/** Assets on the current release that the new snapshot does not produce — deleted, so nothing stale lingers. */
export function staleAssets(existing: string[], produced: string[]): string[] {
  void existing, produced;
  throw new Error("staleAssets: not implemented");
}
