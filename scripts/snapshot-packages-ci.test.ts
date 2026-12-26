import { describe, expect, test } from "bun:test";
import { spawnSync } from "node:child_process";
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";

/** The snapshot packages hold the binaries Bazel linked, checked and not rewritten. */

type Step = { name?: string; uses?: string; run?: string };
type Job = { name?: string; env?: Record<string, string>; steps?: Step[] };

const ROOT = join(import.meta.dir, "..");
const jobs = () =>
  Object.values(
    (Bun.YAML.parse(readFileSync(join(ROOT, ".github/workflows/ci.yml"), "utf8")) as { jobs: Record<string, Job> }).jobs,
  );

/** Writes `content` at `path` below `dir`, with the mode given. */
function put(dir: string, path: string, content: string, mode = 0o644) {
  mkdirSync(dirname(join(dir, path)), { recursive: true });
  writeFileSync(join(dir, path), content);
  chmodSync(join(dir, path), mode);
}

/**
 * A packaging job's workspace as its steps find it after downloading the release set: the artifact
 * service keeps no file mode, so every binary arrives as 0644.
 */
function downloadedReleaseSet(binaries: Record<string, string>) {
  const dir = mkdtempSync(join(tmpdir(), "snapshot-job-"));
  for (const [name, content] of Object.entries(binaries)) put(dir, `release-set/${name}`, content);
  for (const file of ["install", "daemon.yaml.production", "supervisor.yaml.production"]) put(dir, file, "");
  put(dir, "packages/tddy-daemon/apparmor/tddy-daemon", "");
  return dir;
}

/**
 * Stands in for `docker run … -e BIN=<name> -v <dir>:/set:ro <image> bash -c <script>`: runs the
 * script here, with the mounted directory where the container has `/set`.
 */
const DOCKER = `#!/bin/bash
args=("$@")
for ((i = 0; i < $#; i++)); do
  case "\${args[i]}" in
    -e) export "\${args[i + 1]}" ;;
    -v) mounted="\${args[i + 1]%:/set:ro}" ;;
  esac
done
script="\${args[$# - 1]}"
script="\${script//\\/set\\//$mounted/}"
exec bash -c "\${script//\\/tmp\\//$SCRATCH/}"
`;

describe.each(["x86_64-unknown-linux-gnu", "aarch64-unknown-linux-gnu"])("Snapshot package (%s)", (triple) => {
  const steps = () => jobs().find((job) => job.name === `Snapshot package (${triple})`)?.steps ?? [];
  const commands = () => steps().map((step) => step.run ?? "").join("\n");

  test("checks the binaries and records the glibc they need", () => {
    expect(commands()).toMatch(/scripts\/check-portable-binary\.sh[^\n]*> *glibc-floor\.txt/);
  });

  test("checks every binary the tarball ships, the example too", () => {
    expect(commands()).toMatch(/check-portable-binary\.sh[^\n]* release-set\/tddy-\* release-set\/examples\/\*/);
  });

  test("checks the binaries against the glibc of the sysroot Bazel links with", () => {
    expect(commands()).toMatch(/check-portable-binary\.sh --glibc-max 2\.31 /);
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
