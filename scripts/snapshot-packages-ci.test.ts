import { describe, expect, test } from "bun:test";
import { spawnSync } from "node:child_process";
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";

/** The snapshot packages hold the binaries Bazel linked, checked and not rewritten. */

type Step = { name?: string; uses?: string; run?: string };
type Job = { name?: string; env?: Record<string, string>; steps?: Step[] };

const ROOT = join(import.meta.dir, "..");
const jobs = () =>
  Object.values(
    (Bun.YAML.parse(readFileSync(join(ROOT, ".github/workflows/release-e2e.yml"), "utf8")) as { jobs: Record<string, Job> }).jobs,
  );

/** Writes `content` at `path` below `dir`, with the mode given. */
function put(dir: string, path: string, content: string, mode = 0o644) {
  mkdirSync(dirname(join(dir, path)), { recursive: true });
  writeFileSync(join(dir, path), content);
  chmodSync(join(dir, path), mode);
}

/**
 * A packaging job's workspace as its steps find it after downloading the release set: the download
 * restores no file mode, so every binary arrives as 0644.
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
# /tmp/ first: the mounted directory may itself lie below it.
script="\${script//\\/tmp\\//$SCRATCH/}"
exec bash -c "\${script//\\/set\\//$mounted/}"
`;

/** A release binary that answers `--version` by exiting with `code`. */
const exiting = (code: number) => `#!/bin/sh\nexit ${code}\n`;

/** A release set whose every binary gives the answer the shipped one gives, but for `others`. */
const releaseSet = (others: Record<string, string> = {}) => ({
  "tddy-coder": exiting(0),
  "tddy-askpass": exiting(1),
  "tddy-remote-git-repo": exiting(128),
  "examples/echo_server": exiting(1),
  ...others,
});

/** Runs a job's tarball step and then its smoke step, as the runner would, over `binaries`. */
function packAndSmoke(steps: Step[], triple: string, binaries: Record<string, string>) {
  const dir = downloadedReleaseSet(binaries);
  put(dir, "bin/docker", DOCKER, 0o755);
  put(dir, "bin/ldd", "#!/bin/sh\necho 'libc.so.6 => /lib/libc.so.6'\n", 0o755);
  const run = (name: string) => {
    const script = steps.find((step) => step.name?.startsWith(name))?.run;
    if (!script) throw new Error(`no step named "${name}…"`);
    return spawnSync("bash", ["-c", script], {
      cwd: dir,
      encoding: "utf8",
      env: { PATH: `${dir}/bin:${process.env.PATH}`, TRIPLE: triple, SCRATCH: dir },
    });
  };
  const packed = run("Build the snapshot tarball");
  if (packed.status !== 0) throw new Error(`the tarball step failed: ${packed.stderr}`);
  const smoked = run("Smoke the binaries");
  return { dir, status: smoked.status, output: smoked.stdout + smoked.stderr };
}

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

  test("packs runnable binaries and smoke-runs them out of the tarball", () => {
    const { dir, status, output } = packAndSmoke(steps(), triple, releaseSet());

    expect(output).not.toContain("::error::");
    expect(status).toBe(0);
    expect(output).toContain("examples/echo_server loads");
    for (const name of Object.keys(releaseSet())) {
      expect(statSync(join(dir, "smoke", name)).mode & 0o777).toBe(0o755);
    }
  });

  test.each([
    ["is not executable", "tddy-coder", 126],
    ["cannot be loaded", "tddy-coder", 127],
    ["dies by a signal", "tddy-coder", 139],
    ["answers 128, which only tddy-remote-git-repo may", "tddy-coder", 128],
    ["is tddy-remote-git-repo dying by a signal", "tddy-remote-git-repo", 134],
  ])("fails the smoke when a binary %s", (_, name, code) => {
    const { status, output } = packAndSmoke(steps(), triple, releaseSet({ [name]: exiting(code) }));

    expect(output).toContain(`${name} could not run (exit ${code}:`);
    expect(status).toBe(1);
  });
});

test("the script that downgraded glibc symbols is gone", () => {
  expect(existsSync(join(ROOT, "scripts", "downgrade-weak-glibc.py"))).toBe(false);
});
