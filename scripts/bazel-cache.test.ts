import { afterEach, describe, expect, test } from "bun:test";
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, utimesSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { type CacheEntry, type CacheFile, cachesToDelete, entriesToPrune, overTheLimit, parseCliArgs, pruneCache, resultsToDelete, saveVerdict } from "./bazel-cache";

/**
 * The Bazel CI cache (Bazel's repository cache: downloads) is written by `master` only, trimmed to the
 * run's working set and capped before it is saved, and the previous entry is deleted after each save —
 * so PRs reuse it and it never grows past one capped entry per os/arch. These decisions are pure; the
 * prune command is also run on a real directory.
 *
 * History: docs/dev/changesets/2026-12-25-bazel-rust-3-bazel-ci-cache.md (#bazel-rust-3 12/12)
 */

const GIB = 1024 ** 3;
const MASTER = "refs/heads/master";
const PREFIX = "bazel-v1-Linux-X64-ubuntu24-";

const entry = (id: number, key: string, ref: string, createdAt: string): CacheEntry => ({ id, key, ref, createdAt, sizeInBytes: 3 * GIB });

describe("the retention of compiled results", () => {
  const RESULTS = "bazel-changed-v2-Linux-X64-ubuntu24-";
  const pull = (number: number) => `refs/pull/${number}/merge`;

  test("keeps the newest entry of master and of each open pull request", () => {
    // Given
    const caches = [
      entry(1, `${RESULTS}master-10-1`, MASTER, "2026-12-27T10:00:00Z"),
      entry(2, `${RESULTS}master-20-1`, MASTER, "2026-12-27T12:00:00Z"),
      entry(3, `${RESULTS}pr-7-30-1`, pull(7), "2026-12-27T10:00:00Z"),
      entry(4, `${RESULTS}pr-7-30-2`, pull(7), "2026-12-27T11:00:00Z"),
      entry(5, `${RESULTS}pr-70-40-1`, pull(70), "2026-12-27T09:00:00Z"),
    ];

    // Then
    expect(resultsToDelete(caches, { isRunning: () => false, openPullRequests: [7, 70], branches: [MASTER] }).map((c) => c.id).sort()).toEqual([1, 3]);
  });

  describe("an entry of master that a newer one replaced", () => {
    // Given: replaced at 11:00 and at 12:00
    const caches = [
      entry(1, `${RESULTS}master-10-1`, MASTER, "2026-12-27T10:00:00Z"),
      entry(2, `${RESULTS}master-20-1`, MASTER, "2026-12-27T11:00:00Z"),
      entry(3, `${RESULTS}master-30-1`, MASTER, "2026-12-27T12:00:00Z"),
      entry(4, `${RESULTS}pr-7-40-1`, pull(7), "2026-12-27T10:00:00Z"),
      entry(5, `${RESULTS}pr-7-50-1`, pull(7), "2026-12-27T11:00:00Z"),
    ];
    const deleted = (pullRequestRunSince?: string) =>
      resultsToDelete(caches, { isRunning: () => false, openPullRequests: [7], branches: [MASTER], pullRequestRunSince: pullRequestRunSince === undefined ? undefined : Date.parse(pullRequestRunSince) }).map(({ id }) => id).sort();

    test("stays while a pull request's run is going that may have started from it", () => {
      expect(deleted("2026-12-27T11:30:00Z")).toEqual([1, 4]);
      expect(deleted("2026-12-27T10:30:00Z")).toEqual([4]);
    });

    test("goes when there is no such run", () => {
      expect(deleted("2026-12-27T12:30:00Z")).toEqual([1, 2, 4]);
      expect(deleted()).toEqual([1, 2, 4]);
    });
  });

  describe("an entry of a run that is not finished", () => {
    // Given: two runs of master at a time. The older commit's run compiled later, so its entry is the newer one.
    const caches = [
      entry(1, `${RESULTS}master-20-1`, MASTER, "2026-12-29T02:52:54Z"),
      entry(2, `${RESULTS}master-10-1`, MASTER, "2026-12-29T02:57:32Z"),
      entry(3, `${RESULTS}pr-7-30-1`, pull(7), "2026-12-29T02:00:00Z"),
      entry(4, `${RESULTS}pr-7-40-1`, pull(7), "2026-12-29T02:30:00Z"),
    ];
    const deleted = (...running: number[]) =>
      resultsToDelete(caches, { isRunning: (run) => running.includes(run), openPullRequests: [7], branches: [MASTER] }).map(({ id }) => id).sort();

    test("stays though a newer one replaced it, because its later jobs start from it", () => {
      expect(deleted(20, 10)).toEqual([3]);
      expect(deleted(30)).toEqual([1]);
    });

    test("goes once its run is finished", () => {
      expect(deleted(10)).toEqual([1, 3]);
    });

    test("of master stays when the caches are too large", () => {
      const doomed = (...running: number[]) => overTheLimit(caches, { limit: 3 * 3 * GIB, isRunning: (run) => running.includes(run) }).map(({ id }) => id);

      expect(doomed(20)).toEqual([3]);
      expect(doomed()).toEqual([1]);
    });
  });

  describe("an entry of the web checks, whose key holds a hash of the Bazel module and version", () => {
    const web = (hash: string, rest: string) => `bazel-changed-web-v1-Linux-X64-${hash.repeat(64)}-${rest}`;
    // Given: master moved from hash `a` to hash `b` at 11:00, for the unsharded job and for shard 1
    const caches = [
      entry(1, web("a", "master-10-1"), MASTER, "2026-12-27T10:00:00Z"),
      entry(2, web("b", "master-20-1"), MASTER, "2026-12-27T11:00:00Z"),
      entry(3, web("a", "shard-1-master-10-1"), MASTER, "2026-12-27T10:00:00Z"),
      entry(4, web("b", "shard-1-master-20-1"), MASTER, "2026-12-27T11:00:00Z"),
      // no newer one of its family: another shard, another host
      entry(5, web("a", "shard-2-master-10-1"), MASTER, "2026-12-27T10:00:00Z"),
      entry(6, web("a", "master-10-1").replace("X64", "ARM64"), MASTER, "2026-12-27T10:00:00Z"),
      entry(7, web("a", "pr-7-30-1"), pull(7), "2026-12-27T09:00:00Z"),
      entry(8, web("b", "pr-7-40-1"), pull(7), "2026-12-27T12:00:00Z"),
    ];
    const deleted = (pullRequestRunSince?: string) =>
      resultsToDelete(caches, { isRunning: () => false, openPullRequests: [7], branches: [MASTER], pullRequestRunSince: pullRequestRunSince === undefined ? undefined : Date.parse(pullRequestRunSince) }).map(({ id }) => id).sort();

    test("goes once master has one of its family under a newer hash", () => {
      expect(deleted()).toEqual([1, 3]);
    });

    test("stays while a pull request's run is going that may have started from it", () => {
      expect(deleted("2026-12-27T10:30:00Z")).toEqual([]);
    });

    test("goes before the entries of pull requests when the caches are too large", () => {
      const doomed = overTheLimit(caches, { limit: 6 * 3 * GIB, isRunning: () => false });

      expect(doomed.map(({ id }) => id).sort()).toEqual([1, 3]);
    });
  });

  test("keeps none of a pull request that is closed, and touches no other cache", () => {
    // Given
    const caches = [
      entry(1, `${RESULTS}pr-7-30-1`, pull(7), "2026-12-27T10:00:00Z"),
      entry(2, `${PREFIX}a-1`, MASTER, "2026-12-20T10:00:00Z"),
      entry(3, `${PREFIX}a-2`, MASTER, "2026-12-21T10:00:00Z"),
      entry(4, "nix-Linux-abc", pull(7), "2026-12-01T10:00:00Z"),
    ];

    // Then
    expect(resultsToDelete(caches, { isRunning: () => false, openPullRequests: [8], branches: [MASTER] }).map((c) => c.id)).toEqual([1]);
  });

  test("keeps those of a run that is going when its pull request is merged or its branch deleted, until it is finished", () => {
    // Given
    const caches = [
      entry(1, `${RESULTS}pr-7-30-1`, pull(7), "2026-12-27T10:00:00Z"),
      entry(2, `${RESULTS}release-pr-7-40-1`, pull(7), "2026-12-27T11:00:00Z"),
      entry(3, `${RESULTS}branch-ci-gone-50-1`, "refs/heads/ci/gone", "2026-12-27T12:00:00Z"),
    ];
    const deleted = (...running: number[]) =>
      resultsToDelete(caches, { isRunning: (run) => running.includes(run), openPullRequests: [], branches: [MASTER] }).map(({ id }) => id).sort();

    // Then
    expect(deleted(40, 50)).toEqual([1]);
    expect(deleted()).toEqual([1, 2, 3]);
  });

  test("keeps the newest entry of a branch, and none of a branch that is deleted", () => {
    // Given
    const caches = [
      entry(1, `${RESULTS}branch-ci-kept-10-1`, "refs/heads/ci/kept", "2026-12-27T10:00:00Z"),
      entry(2, `${RESULTS}branch-ci-kept-20-1`, "refs/heads/ci/kept", "2026-12-27T11:00:00Z"),
      entry(3, `${RESULTS}branch-ci-gone-30-1`, "refs/heads/ci/gone", "2026-12-27T12:00:00Z"),
    ];

    // Then
    expect(resultsToDelete(caches, { isRunning: () => false, openPullRequests: [], branches: [MASTER, "refs/heads/ci/kept"] }).map((c) => c.id).sort()).toEqual([1, 3]);
  });

  test("keeps the newest entry of each shard of a ref, and of the entry without a shard", () => {
    // Given — the component tests save one entry per shard (`Web test shard i of 4`) beside the
    // one entry the `Web tests` job saves, so a replaced one goes and the others stay.
    const caches = [
      entry(1, `${RESULTS}master-10-1`, MASTER, "2026-12-27T10:00:00Z"),
      entry(2, `${RESULTS}shard-1-master-20-1`, MASTER, "2026-12-27T10:30:00Z"),
      entry(3, `${RESULTS}shard-1-master-30-1`, MASTER, "2026-12-27T11:30:00Z"),
      entry(4, `${RESULTS}shard-2-master-40-1`, MASTER, "2026-12-27T11:00:00Z"),
      entry(5, `${RESULTS}shard-1-pr-7-50-1`, pull(7), "2026-12-27T12:00:00Z"),
      entry(6, `${RESULTS}shard-1-pr-7-60-1`, pull(7), "2026-12-27T13:00:00Z"),
    ];

    // Then
    expect(resultsToDelete(caches, { isRunning: () => false, openPullRequests: [7], branches: [MASTER] }).map((c) => c.id).sort()).toEqual([2, 5]);
  });

  test("the retention of the downloads leaves them alone", () => {
    expect(cachesToDelete([entry(1, `${RESULTS}pr-7-30-1`, pull(7), "2026-12-27T10:00:00Z")], { prefix: PREFIX })).toEqual([]);
  });

  test("may be told which pull request was just closed, and takes no other argument", () => {
    expect(parseCliArgs(["results-retention"])).toEqual({ command: "results-retention" });
    expect(parseCliArgs(["results-retention", "--closed", "7"])).toEqual({ command: "results-retention", closed: 7 });
    expect(() => parseCliArgs(["results-retention", "--closed", "x"])).toThrow("--closed");
    expect(() => parseCliArgs(["results-retention", "--prefix", PREFIX])).toThrow("unexpected argument");
  });

  describe("when the entries that are left are still too large", () => {
    // Given entries of 3 GiB each, those of master the oldest
    const caches = [
      entry(1, `${PREFIX}a-1`, MASTER, "2026-12-20T10:00:00Z"),
      entry(2, `${RESULTS}master-20-1`, MASTER, "2026-12-20T11:00:00Z"),
      entry(3, `${RESULTS}pr-7-30-1`, pull(7), "2026-12-27T10:00:00Z"),
      entry(4, `${RESULTS}release-pr-8-40-1`, pull(8), "2026-12-27T09:00:00Z"),
      entry(5, `${RESULTS}branch-ci-kept-50-2`, "refs/heads/ci/kept", "2026-12-27T11:00:00Z"),
      entry(6, "nix-Linux-abc", MASTER, "2026-12-01T10:00:00Z"),
    ];
    const dropped = (limitGib: number, running: number[] = []) => overTheLimit(caches, { limit: limitGib * GIB, isRunning: (run) => running.includes(run) }).map(({ id }) => id);

    test("the oldest of pull requests and branches go, until the rest fits", () => {
      expect(dropped(18)).toEqual([]);
      expect(dropped(17)).toEqual([4]);
      expect(dropped(12)).toEqual([4, 3]);
    });

    test("what master saved stays, and so does any other cache, even when they alone are too large", () => {
      expect(dropped(1)).toEqual([4, 3, 5]);
    });

    test("an entry of master that a newer one replaced goes before any of a pull request", () => {
      const replaced = entry(7, `${RESULTS}master-10-1`, MASTER, "2026-12-20T10:30:00Z");

      expect(overTheLimit([...caches, replaced], { limit: 18 * GIB, isRunning: (run) => run !== 10 }).map(({ id }) => id)).toEqual([7]);
      expect(overTheLimit([...caches, replaced], { limit: 17 * GIB, isRunning: () => false }).map(({ id }) => id)).toEqual([7, 4]);
    });

    test("the entry of a run that is not finished stays: its later jobs start from it", () => {
      expect(dropped(17, [40])).toEqual([3]);
    });
  });
});

test("a pull request that closes loses its entries at once, by the script of master", () => {
  // Given
  const workflow = Bun.YAML.parse(readFileSync(join(import.meta.dir, "../.github/workflows/closed-pull-request.yml"), "utf8")) as any;

  // When
  const [checkout, , clean] = workflow.jobs["drop-its-cache"].steps;

  // Then
  expect(workflow.on).toEqual({ pull_request: { types: ["closed"] } });
  expect(workflow.permissions).toEqual({ actions: "write", contents: "read", "pull-requests": "read" });
  expect(checkout.with.ref).toBe("${{ github.event.repository.default_branch }}");
  expect(clean.env.CLOSED).toBe("${{ github.event.pull_request.number }}");
  expect(clean.run).toBe('bun scripts/bazel-cache.ts results-retention --closed "$CLOSED"');
});

describe("retention", () => {
  test("keeps the newest master entry of the prefix and deletes the older ones", () => {
    // Given
    const caches = [
      entry(1, `${PREFIX}aaa-100`, MASTER, "2026-12-20T10:00:00Z"),
      entry(3, `${PREFIX}bbb-300`, MASTER, "2026-12-25T10:00:00Z"),
      entry(2, `${PREFIX}aaa-200`, MASTER, "2026-12-22T10:00:00Z"),
    ];

    // When
    const doomed = cachesToDelete(caches, { prefix: PREFIX });

    // Then
    expect(doomed.map((c) => c.id).sort()).toEqual([1, 2]);
  });

  test("keep widens how many of the newest master entries survive", () => {
    // Given
    const caches = [
      entry(1, `${PREFIX}a-1`, MASTER, "2026-12-20T10:00:00Z"),
      entry(2, `${PREFIX}a-2`, MASTER, "2026-12-21T10:00:00Z"),
      entry(3, `${PREFIX}a-3`, MASTER, "2026-12-22T10:00:00Z"),
    ];

    // When
    const doomed = cachesToDelete(caches, { prefix: PREFIX, keep: 2 });

    // Then
    expect(doomed.map((c) => c.id)).toEqual([1]);
  });

  test("a bazel entry on any ref but master is deleted, whatever its prefix", () => {
    // Given
    const caches = [
      entry(1, `${PREFIX}a-1`, MASTER, "2026-12-20T10:00:00Z"),
      entry(2, `${PREFIX}a-2`, "refs/pull/1400/merge", "2026-12-25T10:00:00Z"),
      entry(3, "bazel-v1-Linux-X64-a-3", "refs/heads/feature/x", "2026-12-25T11:00:00Z"),
    ];

    // When
    const doomed = cachesToDelete(caches, { prefix: PREFIX });

    // Then
    expect(doomed.map((c) => c.id).sort()).toEqual([2, 3]);
  });

  test("master entries of another os/arch prefix, and every non-bazel entry, are never selected", () => {
    // Given
    const caches = [
      entry(1, `${PREFIX}a-1`, MASTER, "2026-12-25T10:00:00Z"),
      entry(2, "bazel-v1-Linux-ARM64-ubuntu24-a-1", MASTER, "2026-12-20T10:00:00Z"),
      entry(3, "nix-Linux-abc", MASTER, "2026-12-01T10:00:00Z"),
      entry(4, "nix-Linux-ARM64-abc", "refs/pull/9/merge", "2026-12-01T10:00:00Z"),
      entry(5, "debian-cloud-image-debian-12-genericcloud-amd64.qcow2-v1", MASTER, "2026-11-01T10:00:00Z"),
    ];

    // When
    const doomed = cachesToDelete(caches, { prefix: PREFIX });

    // Then
    expect(doomed).toEqual([]);
  });

  test("an empty listing deletes nothing", () => {
    // When
    const doomed = cachesToDelete([], { prefix: PREFIX });

    // Then
    expect(doomed).toEqual([]);
  });
});

describe("prune", () => {
  const MARKER = Date.parse("2026-12-25T12:00:00Z");
  const download = (path: string, mtime: string, size = 10): CacheFile => ({ path, mtimeMs: Date.parse(mtime), size });

  test("selects exactly the entries modified before the marker", () => {
    // Given
    const entries = [
      download("content_addressable/sha256/00/file", "2026-12-25T11:59:59Z"),
      download("content_addressable/sha256/11/file", "2026-12-25T12:00:01Z"),
      download("content_addressable/sha256/22/file", "2026-12-25T12:00:00Z"),
    ];

    // When
    const doomed = entriesToPrune(entries, MARKER);

    // Then
    expect(doomed.map((e) => e.path)).toEqual(["content_addressable/sha256/00/file"]);
  });

  describe("on a real directory", () => {
    let dir = "";
    afterEach(() => {
      if (dir) rmSync(dir, { recursive: true, force: true });
    });

    const put = (relative: string, bytes: number, mtime: string) => {
      const path = join(dir, relative);
      mkdirSync(join(path, ".."), { recursive: true });
      writeFileSync(path, "x".repeat(bytes));
      const when = new Date(mtime);
      utimesSync(path, when, when);
      return path;
    };

    test("deletes the untouched files, keeps the touched ones, and reports both sizes", () => {
      // Given
      dir = mkdtempSync(join(tmpdir(), "bazel-cache-prune-"));
      const stale = put("content_addressable/sha256/00/file", 100, "2026-12-24T00:00:00Z");
      const staleToo = put("content_addressable/sha256/aa/file", 300, "2026-12-25T11:00:00Z");
      const used = put("content_addressable/sha256/bb/file", 50, "2026-12-25T12:30:00Z");
      put("content_addressable/sha256/cc/file", 7, "2026-12-25T12:40:00Z");

      // When
      const result = pruneCache(dir, MARKER, [stale, staleToo, used]);

      // Then: of the two it keeps, one was not there before
      expect(result).toEqual({ removed: 2, removedBytes: 400, keptBytes: 57, added: 1 });
      expect(existsSync(stale)).toBe(false);
      expect(existsSync(staleToo)).toBe(false);
      expect(existsSync(used)).toBe(true);
    });

    test("keeps the marker beside a download that was read, which Bazel does not touch but needs to use the download again", () => {
      // Given: Bazel names where a download came from in an empty `id-…` file, and reads that name without touching it
      dir = mkdtempSync(join(tmpdir(), "bazel-cache-prune-"));
      put("content_addressable/sha256/bb/file", 50, "2026-12-25T12:30:00Z");
      const origin = put("content_addressable/sha256/bb/id-0f8a", 0, "2026-12-24T00:00:00Z");
      const staleOrigin = put("content_addressable/sha256/aa/id-4b85", 0, "2026-12-24T00:00:00Z");
      put("content_addressable/sha256/aa/file", 300, "2026-12-24T00:00:00Z");

      // When
      const result = pruneCache(dir, MARKER, []);

      // Then
      expect(existsSync(origin)).toBe(true);
      expect(existsSync(staleOrigin)).toBe(false);
      expect(result).toEqual({ removed: 2, removedBytes: 300, keptBytes: 50, added: 2 });
    });

    test("a missing directory is an error naming it, never an empty success", () => {
      // Given
      const missing = join(tmpdir(), "bazel-cache-prune-does-not-exist");

      // When
      const run = () => pruneCache(missing, MARKER, []);

      // Then
      expect(run).toThrow(missing);
    });
  });
});

describe("whether to save", () => {
  const pruned = (keptBytes: number, changes: { added?: number; removed?: number } = { added: 1 }) => ({ removed: 0, removedBytes: 0, added: 0, keptBytes, ...changes });

  test("a cache under the ceiling is saved when a download is new, or an old one went", () => {
    expect(saveVerdict(pruned(3.5 * GIB, { added: 1 }), 4)).toMatchObject({ save: true, warn: false });
    expect(saveVerdict(pruned(3.5 * GIB, { removed: 1 }), 4)).toMatchObject({ save: true, warn: false });
  });

  test("a cache that holds what the last entry holds is not saved again, which is no warning", () => {
    // When
    const verdict = saveVerdict(pruned(3.5 * GIB, {}), 4);

    // Then
    expect(verdict).toMatchObject({ save: false, warn: false });
    expect(verdict.message).toContain("nothing new");
  });

  test("a cache over the ceiling is refused, the message naming its size and the ceiling", () => {
    // When
    const verdict = saveVerdict(pruned(4.2 * GIB), 4);

    // Then
    expect(verdict).toMatchObject({ save: false, warn: true });
    expect(verdict.message).toContain("4.2 GiB");
    expect(verdict.message).toContain("4 GiB");
  });
});

describe("command line", () => {
  test("prune takes the repository cache directory, the marker file and the ceiling", () => {
    // When
    const args = parseCliArgs(["prune", "/cache/repo", "--marker", "/tmp/marker", "--max-gb", "4"]);

    // Then
    expect(args).toEqual({ command: "prune", dir: "/cache/repo", marker: "/tmp/marker", maxGb: 4 });
  });

  test("prune takes no second directory: the repository cache is the whole entry", () => {
    // When
    const also = () => parseCliArgs(["prune", "/cache/repo", "--marker", "/tmp/marker", "--max-gb", "4", "--also", "/cache/disk"]);

    // Then
    expect(also).toThrow("unexpected argument '--also'");
  });

  test("retention takes the os/arch prefix", () => {
    // When
    const args = parseCliArgs(["retention", "--prefix", PREFIX]);

    // Then
    expect(args).toEqual({ command: "retention", prefix: PREFIX });
  });

  test("an unknown command is refused with the usage", () => {
    // When
    const parse = () => parseCliArgs(["evict", "--prefix", PREFIX]);

    // Then
    expect(parse).toThrow("usage:");
  });

  test("prune without a ceiling, or with one that is not a positive number, is refused", () => {
    // When
    const missing = () => parseCliArgs(["prune", "/cache/repo", "--marker", "/tmp/marker"]);
    const notANumber = () => parseCliArgs(["prune", "/cache/repo", "--marker", "/tmp/marker", "--max-gb", "lots"]);

    // Then
    expect(missing).toThrow("--max-gb");
    expect(notANumber).toThrow("--max-gb");
  });

  test("a repeated or foreign flag is refused, never silently taken", () => {
    // When
    const repeated = () => parseCliArgs(["retention", "--prefix", PREFIX, "--prefix", "bazel-v1-other-"]);
    const foreign = () => parseCliArgs(["retention", "--prefix", PREFIX, "--marker", "/tmp/marker"]);

    // Then
    expect(repeated).toThrow("unexpected argument '--prefix'");
    expect(foreign).toThrow("unexpected argument '--marker'");
  });
});
