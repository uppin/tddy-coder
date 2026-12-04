import { describe, expect, test } from "bun:test";
import { spawnSync } from "node:child_process";
import { chmodSync, mkdtempSync, readdirSync, statSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

/**
 * The release set CI hands from the build to the publisher is exactly what `./install` ships —
 * read from install's INSTALLED_BINARIES (plus tddy-supervisor, which install adds under
 * --systemd), never restated in a workflow.
 *
 * `INSTALL_SCRIPT` points the script at a stand-in install, so the set under test is the one the
 * test wrote, not whatever the real install says today.
 *
 * Plan: docs/dev/1-WIP/2026-12-04-snapshot-master-release-ci.md (#snapshot 2/4)
 */

const SCRIPT = join(import.meta.dir, "stage-release-set.sh");

function anInstallShipping(binaries: string[]): string {
  const dir = mkdtempSync(join(tmpdir(), "stage-release-install-"));
  const install = join(dir, "install");
  writeFileSync(
    install,
    [
      "#!/usr/bin/env bash",
      `INSTALLED_BINARIES=(${binaries.join(" ")})`,
      'if [[ "$want_systemd" == true ]]; then',
      '  INSTALLED_BINARIES=(tddy-supervisor "${INSTALLED_BINARIES[@]}")',
      "fi",
      "",
    ].join("\n"),
  );
  return install;
}

function aProfileDirWith(binaries: string[]): string {
  const dir = mkdtempSync(join(tmpdir(), "stage-release-profile-"));
  for (const name of binaries) {
    writeFileSync(join(dir, name), `#!/bin/sh\necho ${name}\n`);
    chmodSync(join(dir, name), 0o644);
  }
  return dir;
}

function stage(install: string, profileDir: string) {
  const out = mkdtempSync(join(tmpdir(), "stage-release-out-"));
  const run = spawnSync("bash", [SCRIPT, profileDir, out], {
    env: { PATH: process.env.PATH, INSTALL_SCRIPT: install },
    encoding: "utf8",
  });
  return { status: run.status, stderr: run.stderr, out, staged: readdirSync(out).sort() };
}

describe("stage-release-set.sh", () => {
  test("stages exactly the binaries install ships, plus the supervisor", () => {
    // Given
    const install = anInstallShipping(["tddy-daemon", "tddy-coder", "tddy-tools"]);
    const profile = aProfileDirWith(["tddy-daemon", "tddy-coder", "tddy-tools", "tddy-supervisor"]);

    // When
    const result = stage(install, profile);

    // Then
    expect(result.status).toBe(0);
    expect(result.staged).toEqual(["tddy-coder", "tddy-daemon", "tddy-supervisor", "tddy-tools"]);
  });

  test("stages them executable", () => {
    // Given
    const install = anInstallShipping(["tddy-daemon"]);
    const profile = aProfileDirWith(["tddy-daemon", "tddy-supervisor"]);

    // When
    const result = stage(install, profile);

    // Then
    expect(result.staged.map((name) => statSync(join(result.out, name)).mode & 0o777)).toEqual([0o755, 0o755]);
  });

  test("fails naming every binary the profile directory lacks", () => {
    // Given
    const install = anInstallShipping(["tddy-daemon", "tddy-coder", "tddy-index-daemon"]);
    const profile = aProfileDirWith(["tddy-daemon", "tddy-supervisor"]);

    // When
    const result = stage(install, profile);

    // Then
    expect(result.status).not.toBe(0);
    expect(result.stderr).toContain("tddy-coder");
    expect(result.stderr).toContain("tddy-index-daemon");
  });

  test("ignores binaries install does not ship", () => {
    // Given
    const install = anInstallShipping(["tddy-daemon"]);
    const profile = aProfileDirWith(["tddy-daemon", "tddy-supervisor", "tddy-demo", "tddy-acp-stub"]);

    // When
    const result = stage(install, profile);

    // Then
    expect(result.staged).toEqual(["tddy-daemon", "tddy-supervisor"]);
  });
});
