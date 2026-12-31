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

import { readFileSync } from "node:fs";

export type Platform = { triple: string; debArch: string };

/** The Linux targets CI builds release binaries for. */
export const PLATFORMS: Platform[] = [
  { triple: "x86_64-unknown-linux-gnu", debArch: "amd64" },
  { triple: "aarch64-unknown-linux-gnu", debArch: "arm64" },
];

/** The `master` ruleset's required status checks (docs/dev/guides/ci.md § Making the checks required). */
export const REQUIRED_CHECKS: string[] = [
  "Rust lint",
  "Rust build",
  "Rust tests",
  "Generated code",
  "Web lint",
  "Web build",
  "Web tests",
  "E2E tests",
];

/** One `Snapshot desktop (<triple>)` check per platform (#snapshot 4/4). */
export const DESKTOP_CHECKS: string[] = PLATFORMS.map(
  ({ triple }) => `Snapshot desktop (${triple})`,
);

/**
 * The checks a snapshot additionally needs beside the ruleset's required set: the check `Release
 * build`, whose binaries are the ones the snapshot publishes, plus one `Snapshot package
 * (<triple>)` per platform and one `Snapshot desktop (<triple>)` per platform (#snapshot 4/4).
 */
export const SNAPSHOT_CHECKS: string[] = [
  "Release build",
  ...PLATFORMS.map(({ triple }) => `Snapshot package (${triple})`),
  ...DESKTOP_CHECKS,
];

/** Per platform `tddy-snapshot-<triple>.tar.gz` and `tddy-snapshot-<debArch>.deb`, then `tddy-web-snapshot.tar.gz` and `SHA256SUMS`. */
export function snapshotAssetNames(platforms: Platform[]): string[] {
  const perPlatform = platforms.flatMap(({ triple, debArch }) => [
    `tddy-snapshot-${triple}.tar.gz`,
    `tddy-snapshot-${debArch}.deb`,
  ]);
  return [...perPlatform, "tddy-web-snapshot.tar.gz", "SHA256SUMS"];
}

const pad2 = (n: number): string => String(n).padStart(2, "0");

/** `<crate version>~snapshot.<UTC yyyymmddHHMM>.<sha7>` — sorts below the release it precedes, and by build time. */
export function debVersion(crateVersion: string, builtAt: Date, sha: string): string {
  const stamp =
    `${builtAt.getUTCFullYear()}${pad2(builtAt.getUTCMonth() + 1)}${pad2(builtAt.getUTCDate())}` +
    `${pad2(builtAt.getUTCHours())}${pad2(builtAt.getUTCMinutes())}`;
  return `${crateVersion}~snapshot.${stamp}.${sha.slice(0, 7)}`;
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
  if (input.event !== "push") {
    return { publish: false, reason: `not a push: ${input.event}` };
  }
  if (input.headRepository !== input.repository) {
    return {
      publish: false,
      reason: `head is from ${input.headRepository}, not ${input.repository}`,
    };
  }
  if (input.headBranch !== "master") {
    return { publish: false, reason: `not master: ${input.headBranch}` };
  }
  const runsByName = new Map(input.checkRuns.map((run) => [run.name, run]));
  for (const name of [...REQUIRED_CHECKS, ...SNAPSHOT_CHECKS]) {
    const run = runsByName.get(name);
    if (!run) {
      return { publish: false, reason: `missing: ${name}` };
    }
    if (run.status !== "completed") {
      return { publish: false, reason: `not finished: ${name}` };
    }
    if (run.conclusion !== "success") {
      return { publish: false, reason: `not green: ${name} (${run.conclusion})` };
    }
  }
  if (input.currentSnapshotSha !== null && !input.currentIsAncestor) {
    return {
      publish: false,
      reason: `snapshot is at ${input.currentSnapshotSha.slice(0, 7)}, which is not an ancestor of ${input.sha.slice(0, 7)}`,
    };
  }
  if (input.currentSnapshotSha === input.sha) {
    return { publish: false, reason: `snapshot already at ${input.sha.slice(0, 7)}` };
  }
  return { publish: true };
}

/** `SHA256SUMS` content: `<sha256>  <name>` per line, as `sha256sum` prints it, newline-terminated. */
export function sha256sums(files: { name: string; sha256: string }[]): string {
  return files.map(({ name, sha256 }) => `${sha256}  ${name}\n`).join("");
}

/** UTC ISO 8601 at whole-second precision, as the release notes and the .deb version stamp time. */
const isoUtc = (d: Date): string =>
  `${d.getUTCFullYear()}-${pad2(d.getUTCMonth() + 1)}-${pad2(d.getUTCDate())}` +
  `T${pad2(d.getUTCHours())}:${pad2(d.getUTCMinutes())}:${pad2(d.getUTCSeconds())}Z`;

/** The release body: commit, build time (UTC, ISO 8601), the glibc floor, the run, and every asset's checksum. */
export function renderReleaseNotes(input: {
  sha: string;
  builtAt: Date;
  glibcFloor: string;
  runUrl: string;
  checksums: { name: string; sha256: string }[];
}): string {
  return [
    `Snapshot build of ${input.sha}.`,
    "",
    `- Built: ${isoUtc(input.builtAt)}`,
    `- glibc floor of the command-line binaries: glibc ${input.glibcFloor} — each smoke-ran on stock Ubuntu 22.04 and 24.04`,
    "- the desktop bundles need Ubuntu 22.04's glibc 2.35",
    `- Build run: ${input.runUrl}`,
    "",
    "## Checksums",
    "",
    "```",
    ...input.checksums.map(({ name, sha256 }) => `${sha256}  ${name}`),
    "```",
    "",
  ].join("\n");
}

/** Assets on the current release that the new snapshot does not produce — deleted, so nothing stale lingers. */
export function staleAssets(existing: string[], produced: string[]): string[] {
  return existing.filter((name) => !produced.includes(name));
}

// ---------------------------------------------------------------------------
// CLI — the thin face snapshot.yml calls. `decide` gathers the inputs the pure
// decision needs from GitHub (check runs of the commit, the current `snapshot`
// tag, ancestorship) and prints the decision as one JSON line.
// ---------------------------------------------------------------------------

interface DecideArgs {
  event: string;
  headBranch: string;
  headRepository: string;
  repository: string;
  sha: string;
}

function parseDecideArgs(argv: string[]): DecideArgs {
  const args: Record<string, string> = {};
  for (let i = 0; i < argv.length; i += 2) {
    const flag = argv[i];
    const value = argv[i + 1];
    if (!flag.startsWith("--") || value === undefined) {
      throw new Error(`decide: expected --<flag> <value> pairs, got ${JSON.stringify(argv)}`);
    }
    args[flag.slice(2)] = value;
  }
  for (const required of ["event", "head-branch", "head-repository", "repository", "sha"]) {
    if (args[required] === undefined) {
      throw new Error(`decide: missing --${required}`);
    }
  }
  return {
    event: args.event,
    headBranch: args["head-branch"],
    headRepository: args["head-repository"],
    repository: args.repository,
    sha: args.sha,
  };
}

/** Every check run recorded on the commit, deduplicated to the newest run per check name. */
function gatherCheckRuns(repository: string, sha: string): CheckRun[] {
  const out = Bun.spawnSync(
    [
      "gh",
      "api",
      `repos/${repository}/commits/${sha}/check-runs`,
      "--paginate",
      "--jq",
      '.check_runs[] | {id: .id, name: .name, status: .status, conclusion: .conclusion}',
    ],
    { stdout: "pipe", stderr: "pipe" },
  );
  if (out.exitCode !== 0) {
    throw new Error(`decide: gh api check-runs failed: ${out.stderr.toString().trim()}`);
  }
  const byName = new Map<string, CheckRun & { id: number }>();
  for (const line of out.stdout.toString().split("\n")) {
    if (line.trim() === "") continue;
    const run = JSON.parse(line) as CheckRun & { id: number };
    const previous = byName.get(run.name);
    if (!previous || run.id > previous.id) {
      byName.set(run.name, run);
    }
  }
  return [...byName.values()].map(({ name, status, conclusion }) => ({ name, status, conclusion }));
}

/** The commit the `snapshot` tag points at, or null when the tag does not exist yet. */
function currentSnapshotSha(repository: string): string | null {
  const ref = Bun.spawnSync(
    ["gh", "api", `repos/${repository}/git/ref/tags/snapshot`, "--jq", ".object.sha"],
    { stdout: "pipe", stderr: "pipe" },
  );
  if (ref.exitCode !== 0) return null;
  return ref.stdout.toString().trim() || null;
}

/** Whether `ancestor` is an ancestor of (or identical to) `descendant`, per GitHub's compare API. */
function isAncestor(repository: string, ancestor: string, descendant: string): boolean {
  const compare = Bun.spawnSync(
    ["gh", "api", `repos/${repository}/compare/${ancestor}...${descendant}`, "--jq", ".status"],
    { stdout: "pipe", stderr: "pipe" },
  );
  if (compare.exitCode !== 0) {
    throw new Error(`decide: gh api compare failed: ${compare.stderr.toString().trim()}`);
  }
  const status = compare.stdout.toString().trim();
  return status === "ahead" || status === "identical";
}

/** `decide` — gather the inputs from GitHub, decide, print one JSON line. */
function runDecide(argv: string[]): void {
  const args = parseDecideArgs(argv);
  const checkRuns = gatherCheckRuns(args.repository, args.sha);
  const snapshotSha = currentSnapshotSha(args.repository);
  const currentIsAncestor =
    snapshotSha !== null ? isAncestor(args.repository, snapshotSha, args.sha) : false;
  const decision = publishDecision({
    ...args,
    checkRuns,
    currentSnapshotSha: snapshotSha,
    currentIsAncestor,
  });
  console.log(JSON.stringify(decision));
}

interface DebVersionArgs {
  crateVersion: string;
  unixSeconds: string;
  sha: string;
}

/** `deb-version` — the `.deb` package version CI's packaging job writes into the control file. */
function runDebVersion(argv: string[]): void {
  const args: Record<string, string> = {};
  for (let i = 0; i < argv.length; i += 2) {
    if (!argv[i].startsWith("--")) {
      throw new Error(`deb-version: expected --<flag> <value> pairs, got ${JSON.stringify(argv)}`);
    }
    args[argv[i].slice(2)] = argv[i + 1];
  }
  const crateVersion = args["crate-version"];
  const unixSeconds = args["unix-seconds"];
  const sha = args.sha;
  if (crateVersion === undefined || unixSeconds === undefined || sha === undefined) {
    throw new Error("deb-version: needs --crate-version, --unix-seconds and --sha");
  }
  console.log(debVersion(crateVersion, new Date(Number(unixSeconds) * 1000), sha));
}

interface NotesArgs {
  sha: string;
  builtAtSeconds: string;
  glibcFloor: string;
  runUrl: string;
  sumsFile: string;
}

/** `notes` — the release body, checksums read from the freshly written SHA256SUMS. */
function runNotes(argv: string[]): void {
  const args: Record<string, string> = {};
  for (let i = 0; i < argv.length; i += 2) {
    if (!argv[i].startsWith("--")) {
      throw new Error(`notes: expected --<flag> <value> pairs, got ${JSON.stringify(argv)}`);
    }
    args[argv[i].slice(2)] = argv[i + 1];
  }
  const sha = args.sha;
  const builtAtSeconds = args["built-at-seconds"];
  const glibcFloor = args["glibc-floor"];
  const runUrl = args["run-url"];
  const sumsFile = args.sums;
  if (
    sha === undefined || builtAtSeconds === undefined || glibcFloor === undefined ||
    runUrl === undefined || sumsFile === undefined
  ) {
    throw new Error("notes: needs --sha, --built-at-seconds, --glibc-floor, --run-url and --sums");
  }
  // The SHA256SUMS the publisher just wrote, parsed back into (name, sha256) pairs.
  const checksums = readFileSync(sumsFile, "utf8")
    .split("\n")
    .filter((line) => line.trim() !== "")
    .map((line) => {
      const [sha256, name] = line.split(/ {2}/);
      if (sha256 === undefined || name === undefined) {
        throw new Error(`notes: not a sha256sum line: ${JSON.stringify(line)}`);
      }
      return { name, sha256 };
    });
  console.log(
    renderReleaseNotes({
      sha,
      builtAt: new Date(Number(builtAtSeconds) * 1000),
      glibcFloor,
      runUrl,
      checksums,
    }),
  );
}

if (import.meta.main) {
  const [command, ...rest] = Bun.argv.slice(2);
  switch (command) {
    case "decide":
      runDecide(rest);
      break;
    case "deb-version":
      runDebVersion(rest);
      break;
    case "notes":
      runNotes(rest);
      break;
    default:
      console.error(
        "usage: bun scripts/snapshot-release.ts <decide|deb-version|notes> [--flag value ...]",
      );
      process.exit(2);
  }
}

/**
 * Per platform `tddy-desktop-snapshot-<debArch>.deb` and `tddy-desktop-snapshot-<arch>.AppImage`, where
 * `<arch>` is the triple's first component (AppImage's own architecture naming). Uploaded beside
 * `snapshotAssetNames` and covered by `SHA256SUMS` (#snapshot 4/4).
 */
export function desktopAssetNames(platforms: Platform[]): string[] {
  return platforms.flatMap(({ debArch, triple }) => [
    `tddy-desktop-snapshot-${debArch}.deb`,
    `tddy-desktop-snapshot-${triple.split("-")[0]}.AppImage`,
  ]);
}
