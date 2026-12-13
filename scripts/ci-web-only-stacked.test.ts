import { describe, expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { classificationFiles, classifyChangedFiles } from "./ci-web-only";
import { readWorkspace } from "./web-affected";

/**
 * Stacked-PR classification (#snapshot-only 2/3): a PR is classified on the cumulative
 * diff from its merge-base with master, so Rust anywhere below it in a stack forces full.
 * Plan: docs/dev/1-WIP/2026-12-13-ci-stacked-web-only.md
 */

const REPO_ROOT = join(import.meta.dir, "..");
const workspace = readWorkspace(REPO_ROOT);

describe("classificationFiles", () => {
  test("returns the cumulative files from the merge-base with master to the head", () => {
    // Given a stack whose parent changed Rust and whose top PR changed only web files
    const changedBetween = (base: string, head: string) =>
      base === "merge-base-sha" && head === "head-sha"
        ? ["packages/tddy-daemon/src/lib.rs", "packages/tddy-web/src/App.tsx"]
        : [];
    const mergeBase = (masterRef: string, head: string) =>
      masterRef === "origin/master" && head === "head-sha" ? "merge-base-sha" : "";
    // When
    const files = classificationFiles(changedBetween, mergeBase, "origin/master", "head-sha");
    // Then both the parent's Rust path and the top PR's web path are in the list
    expect(files).toEqual(["packages/tddy-daemon/src/lib.rs", "packages/tddy-web/src/App.tsx"]);
  });
});

describe("stacked classification", () => {
  test("a web-only PR stacked on a Rust-changing parent classifies full", () => {
    // Given the cumulative file list of such a stack
    const files = ["packages/tddy-daemon/src/lib.rs", "packages/tddy-web/src/App.tsx"];
    // When / Then
    expect(classifyChangedFiles(files, workspace)).toBe("full");
  });

  test("an all-web stack still classifies web-only", () => {
    // Given a stack that is web-only all the way down
    const files = ["packages/tddy-web/src/App.tsx", "packages/tddy-web/src/theme.css"];
    // When / Then
    expect(classifyChangedFiles(files, workspace)).toBe("web-only");
  });
});

describe("build gate wiring", () => {
  test("the build gate asks the classifier for the cumulative merge-base diff", () => {
    // Given
    const gate = readFileSync(join(REPO_ROOT, ".github", "workflows", "build-gate.yml"), "utf8");
    // Then the gate resolves a merge-base with master for the classification
    expect(gate).toContain("merge-base");
    expect(gate).toContain("--master");
  });
});
