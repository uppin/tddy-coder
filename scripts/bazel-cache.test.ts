import { afterEach, describe, expect, test } from "bun:test";
import { existsSync, mkdirSync, mkdtempSync, rmSync, utimesSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { type CacheEntry, cachesToDelete, type DiskEntry, directoryBytes, entriesToPrune, parseCliArgs, pruneDiskCache, sizeVerdict } from "./bazel-cache";

/**
 * The Bazel CI cache is written by `master` only, trimmed to the run's working set and capped before it
 * is saved, and the previous entry is deleted after each save — so PRs reuse it and it never grows past
 * one capped entry per os/arch. These decisions are pure; the prune command is also run on a real
 * directory.
 *
 * Plan: docs/dev/1-WIP/2026-12-25-bazel-rust-3-bazel-ci-cache.md (#bazel-rust-3 12/12)
 */

const GIB = 1024 ** 3;
const MASTER = "refs/heads/master";
const PREFIX = "bazel-v1-Linux-X64-ubuntu24-clang21-";

const entry = (id: number, key: string, ref: string, createdAt: string): CacheEntry => ({ id, key, ref, createdAt, sizeInBytes: 3 * GIB });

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
      entry(2, "bazel-v1-Linux-ARM64-ubuntu24-clang21-a-1", MASTER, "2026-12-20T10:00:00Z"),
      entry(3, "nix-Linux-abc", MASTER, "2026-12-01T10:00:00Z"),
      entry(4, "v0-rust-test-shard-1-Linux-x64-abc", "refs/pull/9/merge", "2026-12-01T10:00:00Z"),
      entry(5, "webrtc-a545de4-linux-x64-release", MASTER, "2026-11-01T10:00:00Z"),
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
  const disk = (path: string, mtime: string, size = 10): DiskEntry => ({ path, mtimeMs: Date.parse(mtime), size });

  test("selects exactly the entries modified before the marker", () => {
    // Given
    const entries = [
      disk("ac/00/old", "2026-12-25T11:59:59Z"),
      disk("cas/11/fresh", "2026-12-25T12:00:01Z"),
      disk("cas/22/at-marker", "2026-12-25T12:00:00Z"),
    ];

    // When
    const doomed = entriesToPrune(entries, MARKER);

    // Then
    expect(doomed.map((e) => e.path)).toEqual(["ac/00/old"]);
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
      const stale = put("ac/00/stale", 100, "2026-12-24T00:00:00Z");
      const staleCas = put("cas/aa/stale", 300, "2026-12-25T11:00:00Z");
      const used = put("cas/bb/used", 50, "2026-12-25T12:30:00Z");

      // When
      const result = pruneDiskCache(dir, MARKER);

      // Then
      expect(result).toEqual({ removed: 2, removedBytes: 400, keptBytes: 50 });
      expect(existsSync(stale)).toBe(false);
      expect(existsSync(staleCas)).toBe(false);
      expect(existsSync(used)).toBe(true);
    });

    test("a missing directory is an error naming it, never an empty success", () => {
      // Given
      const missing = join(tmpdir(), "bazel-cache-prune-does-not-exist");

      // When
      const run = () => pruneDiskCache(missing, MARKER);

      // Then
      expect(run).toThrow(missing);
    });
  });
});

describe("directory size", () => {
  let dir = "";
  afterEach(() => {
    if (dir) rmSync(dir, { recursive: true, force: true });
  });

  test("sums every file under a directory, nested ones included", () => {
    // Given
    dir = mkdtempSync(join(tmpdir(), "bazel-cache-size-"));
    mkdirSync(join(dir, "content_addressable", "sha256"), { recursive: true });
    writeFileSync(join(dir, "top"), "x".repeat(7));
    writeFileSync(join(dir, "content_addressable", "sha256", "blob"), "x".repeat(30));

    // When
    const bytes = directoryBytes(dir);

    // Then
    expect(bytes).toBe(37);
  });

  test("a directory that does not exist holds nothing", () => {
    // When
    const bytes = directoryBytes(join(tmpdir(), "bazel-cache-size-does-not-exist"));

    // Then
    expect(bytes).toBe(0);
  });
});

describe("size ceiling", () => {
  test("a cache under the ceiling is saved", () => {
    // When
    const verdict = sizeVerdict(3.5 * GIB, 4);

    // Then
    expect(verdict.save).toBe(true);
  });

  test("a cache over the ceiling is refused, the message naming its size and the ceiling", () => {
    // When
    const verdict = sizeVerdict(4.2 * GIB, 4);

    // Then
    expect(verdict.save).toBe(false);
    expect(verdict.message).toContain("4.2 GiB");
    expect(verdict.message).toContain("4 GiB");
  });
});

describe("command line", () => {
  test("prune takes the disk cache directory, the marker file and the ceiling", () => {
    // When
    const args = parseCliArgs(["prune", "/cache/disk", "--marker", "/tmp/marker", "--max-gb", "4"]);

    // Then
    expect(args).toEqual({ command: "prune", dir: "/cache/disk", marker: "/tmp/marker", maxGb: 4 });
  });

  test("prune may name a directory saved alongside, which counts toward the ceiling", () => {
    // When
    const args = parseCliArgs(["prune", "/cache/disk", "--marker", "/tmp/marker", "--max-gb", "4", "--also", "/cache/repo"]);

    // Then
    expect(args).toEqual({ command: "prune", dir: "/cache/disk", marker: "/tmp/marker", maxGb: 4, also: "/cache/repo" });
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
    const missing = () => parseCliArgs(["prune", "/cache/disk", "--marker", "/tmp/marker"]);
    const notANumber = () => parseCliArgs(["prune", "/cache/disk", "--marker", "/tmp/marker", "--max-gb", "lots"]);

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
