import { describe, expect, test } from "bun:test";
import { existsSync, readFileSync } from "node:fs";
import { join } from "node:path";

/** The snapshot packages hold the binaries Bazel linked, checked and not rewritten. */

type Step = { uses?: string; run?: string };
type Job = { name?: string; steps?: Step[] };

const ROOT = join(import.meta.dir, "..");
const jobs = () =>
  Object.values(
    (Bun.YAML.parse(readFileSync(join(ROOT, ".github/workflows/ci.yml"), "utf8")) as { jobs: Record<string, Job> }).jobs,
  );

describe.each(["x86_64-unknown-linux-gnu", "aarch64-unknown-linux-gnu"])("Snapshot package (%s)", (triple) => {
  const steps = () => jobs().find((job) => job.name === `Snapshot package (${triple})`)?.steps ?? [];
  const commands = () => steps().map((step) => step.run ?? "").join("\n");

  test("checks the binaries and records the glibc they need", () => {
    expect(commands()).toMatch(/scripts\/check-portable-binary\.sh[^\n]*> *glibc-floor\.txt/);
  });

  test("rewrites no binary", () => {
    expect(commands()).not.toMatch(/patchelf|downgrade-weak-glibc/);
  });

  test("needs no nix", () => {
    expect(steps().filter((step) => /nix/.test(step.uses ?? ""))).toEqual([]);
    expect(commands()).not.toContain("./dev ");
  });
});

test("the script that downgraded glibc symbols is gone", () => {
  expect(existsSync(join(ROOT, "scripts", "downgrade-weak-glibc.py"))).toBe(false);
});
