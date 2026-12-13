import { describe, expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { join } from "node:path";

/**
 * Snapshot-mode guidance pin (#snapshot-only 3/3): every planning and implementation
 * stage named in the changeset carries its snapshot-mode section, in both command
 * mirrors. Plan: docs/dev/1-WIP/2026-12-13-snapshot-only-guidance.md
 */

const REPO_ROOT = join(import.meta.dir, "..");
const read = (path: string) => readFileSync(join(REPO_ROOT, path), "utf8");

const COMMANDS = [
  "plan-streak",
  "plan-red",
  "plan-ft-dev",
  "green",
  "yolo-streak",
  "validate-changes",
  "pr-wrap",
  "fix-pr",
] as const;

describe("snapshot-mode guidance", () => {
  for (const command of COMMANDS) {
    test(`.agents/commands/${command}.md carries a Snapshot mode section naming ./snapshot-mode`, () => {
      // Given / When
      const text = read(join(".agents", "commands", `${command}.md`));
      // Then
      expect(text).toContain("Snapshot mode");
      expect(text).toContain("./snapshot-mode");
    });

    test(`.claude/commands/${command}.md mirrors the snapshot-mode guidance`, () => {
      // Given / When
      const text = read(join(".claude", "commands", `${command}.md`));
      // Then
      expect(text).toContain("Snapshot mode");
      expect(text).toContain("./snapshot-mode");
    });
  }

  test("the planning commands specify the Snapshot mode changeset header", () => {
    // Given
    const planStreak = read(join(".agents", "commands", "plan-streak.md"));
    // Then
    expect(planStreak).toContain("**Snapshot mode:** frontend-only|full");
    expect(planStreak).toContain("ci-web-only");
  });

  test("the green brief specifies switch-on, verify, and the mid-node Rust stop-and-ask", () => {
    // Given
    const green = read(join(".agents", "commands", "green.md"));
    // Then
    expect(green).toContain("./snapshot-mode on");
    expect(green).toContain("build-local");
  });

  test("the pr-stack skill states the stacked-ancestor rule", () => {
    // Given
    const skill = read(join(".agents", "skills", "pr-stack", "SKILL.md"));
    // Then
    expect(skill).toContain("Snapshot mode");
    expect(skill).toContain("build-local");
  });
});
