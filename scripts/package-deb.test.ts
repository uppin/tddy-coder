import { describe, expect, test } from "bun:test";
import { spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

/**
 * The tddy .deb is built by one script, shared by publish.sh and CI's snapshot packaging. Its
 * contents are what install ships (read from install's INSTALLED_BINARIES), codex-acp, the web
 * bundle, the daemon config and the systemd unit — the layout publish.sh has always produced.
 *
 * Needs `dpkg-deb` on PATH (the Linux CI runner has it).
 *
 * Plan: docs/dev/1-WIP/2026-12-04-snapshot-publish.md (#snapshot 3/4)
 */

const SCRIPT = join(import.meta.dir, "package-deb.sh");

type Inputs = { install: string; releaseDir: string; webDist: string; codexAcp: string; out: string };

function inputsShipping(binaries: string[]): Inputs {
  const root = mkdtempSync(join(tmpdir(), "package-deb-"));
  const install = join(root, "install");
  writeFileSync(install, `#!/usr/bin/env bash\nINSTALLED_BINARIES=(${binaries.join(" ")})\n`);
  const releaseDir = join(root, "release");
  mkdirSync(releaseDir);
  for (const name of binaries) writeFileSync(join(releaseDir, name), `#!/bin/sh\necho ${name}\n`);
  const webDist = join(root, "web");
  mkdirSync(webDist);
  writeFileSync(join(webDist, "index.html"), "<!doctype html>\n");
  const codexAcp = join(root, "codex-acp");
  writeFileSync(codexAcp, "#!/bin/sh\n");
  return { install, releaseDir, webDist, codexAcp, out: join(root, "tddy-snapshot-amd64.deb") };
}

function packageDeb(inputs: Inputs) {
  const run = spawnSync(
    "bash",
    [SCRIPT, "--release-dir", inputs.releaseDir, "--web-dist", inputs.webDist, "--codex-acp", inputs.codexAcp,
      "--version", "0.1.0~snapshot.202612040130.833f543", "--arch", "amd64", "--out", inputs.out],
    { env: { PATH: process.env.PATH, INSTALL_SCRIPT: inputs.install }, encoding: "utf8" },
  );
  return { status: run.status, stderr: run.stderr };
}

const dpkgDeb = (...args: string[]) => spawnSync("dpkg-deb", args, { encoding: "utf8" }).stdout;
const contentsOf = (deb: string) =>
  dpkgDeb("-c", deb)
    .split("\n")
    .map((line) => line.split(/\s+/).pop() ?? "")
    .filter((path) => path !== "" && !path.endsWith("/"));

describe("package-deb.sh", () => {
  test("packages every staged binary, codex-acp, the web bundle, the config and the unit", () => {
    // Given
    const inputs = inputsShipping(["tddy-daemon", "tddy-coder", "tddy-tools"]);

    // When
    const result = packageDeb(inputs);

    // Then
    expect(result.status).toBe(0);
    expect(contentsOf(inputs.out).sort()).toEqual([
      "./etc/tddy/daemon.yaml",
      "./lib/systemd/system/tddy-daemon.service",
      "./usr/bin/codex-acp",
      "./usr/bin/tddy-coder",
      "./usr/bin/tddy-daemon",
      "./usr/bin/tddy-tools",
      "./usr/share/tddy/web/index.html",
    ]);
  });

  test("writes the snapshot version and architecture into the control file", () => {
    // Given
    const inputs = inputsShipping(["tddy-daemon"]);

    // When
    packageDeb(inputs);

    // Then
    expect(dpkgDeb("-f", inputs.out, "Package", "Version", "Architecture").trim().split("\n")).toEqual([
      "Package: tddy",
      "Version: 0.1.0~snapshot.202612040130.833f543",
      "Architecture: amd64",
    ]);
  });

  test("fails naming a missing input", () => {
    // Given
    const inputs = inputsShipping(["tddy-daemon", "tddy-index-daemon"]);
    rmSync(join(inputs.releaseDir, "tddy-index-daemon"));

    // When
    const result = packageDeb(inputs);

    // Then
    expect(result.status).not.toBe(0);
    expect(result.stderr).toContain("tddy-index-daemon");
  });
});
