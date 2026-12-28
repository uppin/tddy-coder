import { describe, expect, test } from "bun:test";
import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, readdirSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { aFakeBazel, type FakeBazel } from "./fixtures/fake-bazel";

/**
 * `scripts/bazel-web-dist.sh` builds //packages/tddy-web:dist with Bazel and stages a writable copy
 * of the bundle, so `./release --desktop` and `publish.sh --build` need neither nix nor bun, and
 * `./install` keeps reading packages/tddy-web/dist.
 */

const ROOT = join(import.meta.dir, "..");
const SCRIPT = join(import.meta.dir, "bazel-web-dist.sh");
const TARGET = "//packages/tddy-web:dist";
const BUILT = "bazel-out/k8-opt/bin/packages/tddy-web/dist";

/** A Bazel that built the bundle: one output directory holding the files the bundle has. */
function aBazelThatBuilt(files: Record<string, string>): FakeBazel {
  return aFakeBazel({
    prints: { cquery: `${BUILT}\n` },
    built: Object.fromEntries(Object.entries(files).map(([name, content]) => [`${BUILT}/${name}`, content])),
  });
}

function stage(bazel: FakeBazel, args: string[] = [], out = join(mkdtempSync(join(tmpdir(), "bazel-web-dist-")), "dist")) {
  const run = spawnSync("bash", [SCRIPT, ...args, "--out", out], {
    cwd: ROOT,
    env: { PATH: process.env.PATH, HOME: process.env.HOME, ...bazel.env },
    encoding: "utf8",
  });
  let staged: string[] = [];
  try {
    staged = readdirSync(out, { recursive: true, withFileTypes: true })
      .filter((entry) => !entry.isDirectory())
      .map((entry) => join(entry.parentPath, entry.name).slice(out.length + 1))
      .sort();
  } catch {
    // Nothing was staged: the folder does not exist.
  }
  return { status: run.status, stderr: run.stderr, out, staged };
}

describe("bazel-web-dist.sh", () => {
  test("builds //packages/tddy-web:dist and stages its files under --out", () => {
    // Given
    const bazel = aBazelThatBuilt({ "index.html": "<html></html>", "assets/index-abc.js": "console.log(1)" });

    // When
    const result = stage(bazel);

    // Then
    expect(result.status).toBe(0);
    // `-c opt`, like the desktop app that embeds it, so that the two share one Vite run
    expect(bazel.callsOf("build")).toEqual([["build", "-c", "opt", TARGET]]);
    // `files` prints the path alone; a Starlark list prints it in brackets and quotes
    expect(bazel.callsOf("cquery")).toEqual([["cquery", "-c", "opt", "--output=files", TARGET]]);
    expect(result.staged).toEqual(["assets/index-abc.js", "index.html"]);
    expect(readFileSync(join(result.out, "assets/index-abc.js"), "utf8")).toBe("console.log(1)");
  });

  test("stages a writable copy, not Bazel's read-only output", () => {
    // Given
    const bazel = aBazelThatBuilt({ "index.html": "<html></html>" });

    // When
    const result = stage(bazel);

    // Then
    expect(result.status).toBe(0);
    writeFileSync(join(result.out, "index.html"), "rewritten");
    expect(readFileSync(join(result.out, "index.html"), "utf8")).toBe("rewritten");
  });

  test("replaces what was at --out", () => {
    // Given
    const out = join(mkdtempSync(join(tmpdir(), "bazel-web-dist-")), "dist");
    mkdirSync(out, { recursive: true });
    writeFileSync(join(out, "stale.txt"), "an older bundle");

    // When
    const result = stage(aBazelThatBuilt({ "index.html": "<html></html>" }), [], out);

    // Then
    expect(result.status).toBe(0);
    expect(result.staged).toEqual(["index.html"]);
  });

  test("a failed build stages nothing and fails", () => {
    // Given
    const bazel = aFakeBazel({ exits: { build: 1 } });

    // When
    const result = stage(bazel);

    // Then
    expect(result.status).toBe(1);
    expect(() => readdirSync(result.out)).toThrow();
  });

  test("a build whose bundle holds no index.html fails and is named", () => {
    // Given
    const bazel = aBazelThatBuilt({ "assets/index-abc.js": "console.log(1)" });

    // When
    const result = stage(bazel);

    // Then
    expect(result.status).toBe(1);
    expect(result.stderr).toContain("index.html");
  });

  test("a run without --out is refused before Bazel runs", () => {
    // Given
    const bazel = aFakeBazel();

    // When
    const run = spawnSync("bash", [SCRIPT], {
      cwd: ROOT,
      env: { PATH: process.env.PATH, HOME: process.env.HOME, ...bazel.env },
      encoding: "utf8",
    });

    // Then
    expect(run.status).toBe(2);
    expect(run.stderr).toContain("--out");
    expect(bazel.calls()).toEqual([]);
  });
});

describe("what a release calls", () => {
  test("./release --desktop and publish.sh --build stage the bundle with this script, and run no bun", () => {
    // Given
    const codeOf = (path: string) => readFileSync(join(ROOT, path), "utf8").replace(/^\s*#.*$/gm, "");

    // Then
    expect(codeOf("release")).toContain("scripts/bazel-web-dist.sh");
    expect(codeOf("publish.sh")).toContain("scripts/bazel-web-dist.sh");
    expect(codeOf("release")).not.toContain("bun run build");
    expect(codeOf("publish.sh")).not.toContain("bun run build");
  });
});
