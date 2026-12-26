import { describe, expect, test } from "bun:test";
import { spawnSync } from "node:child_process";
import { chmodSync, existsSync, mkdtempSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

/** `scripts/bundle-desktop.sh` packages a binary Bazel built; it never builds one. */

const ROOT = join(import.meta.dir, "..");
const SCRIPT = join(import.meta.dir, "bundle-desktop.sh");

/** The marker the production target compiles in, and the development target does not. */
const PRODUCTION = "tddy-desktop-mode=production";
const DEVELOPMENT = "tddy-desktop-mode=development";

function aDesktopBinary(mode: string): string {
  const file = join(mkdtempSync(join(tmpdir(), "desktop-binary-")), "tddy-desktop");
  writeFileSync(file, `#!/bin/sh\n# ${mode}\n`);
  chmodSync(file, 0o755);
  return file;
}

function bundle(binary: string, bundles: string, extra: { curl?: string } = {}) {
  const dir = mkdtempSync(join(tmpdir(), "desktop-bundle-"));
  const cargoLog = join(dir, "cargo-calls");
  writeFileSync(join(dir, "cargo"), `#!/bin/sh\necho "$@" >> '${cargoLog}'\nexit 1\n`);
  chmodSync(join(dir, "cargo"), 0o755);
  if (extra.curl !== undefined) {
    writeFileSync(join(dir, "curl"), `#!/bin/sh\n${extra.curl}\n`);
    chmodSync(join(dir, "curl"), 0o755);
  }
  const out = join(dir, "bundle");
  const run = spawnSync("bash", [SCRIPT, "--binary", binary, "--bundles", bundles, "--out", out], {
    cwd: ROOT,
    env: { PATH: `${dir}:${process.env.PATH}`, HOME: process.env.HOME },
    encoding: "utf8",
  });
  return { status: run.status, stderr: run.stderr, out, startedCargo: existsSync(cargoLog) };
}

describe("bundle-desktop.sh", () => {
  test.if(process.platform === "linux")("a .deb holds exactly the binary it was given", () => {
    // Given
    const binary = aDesktopBinary(PRODUCTION);

    // When
    const result = bundle(binary, "deb");

    // Then
    expect(result.status).toBe(0);
    const [deb] = readdirSync(join(result.out, "deb")).filter((name) => name.endsWith(".deb"));
    const unpacked = mkdtempSync(join(tmpdir(), "desktop-deb-"));
    spawnSync("dpkg-deb", ["-x", join(result.out, "deb", deb), unpacked]);
    expect(readFileSync(join(unpacked, "usr/bin/tddy-desktop"), "utf8")).toBe(readFileSync(binary, "utf8"));
  });

  test.if(process.platform === "linux")("a .deb depends on the WebKit and GTK runtime libraries", () => {
    // Given
    const binary = aDesktopBinary(PRODUCTION);

    // When
    const result = bundle(binary, "deb");

    // Then
    expect(result.status).toBe(0);
    const [deb] = readdirSync(join(result.out, "deb")).filter((name) => name.endsWith(".deb"));
    const fields = spawnSync("dpkg-deb", ["-f", join(result.out, "deb", deb)], { encoding: "utf8" }).stdout;
    expect(fields).toContain("Depends: libwebkit2gtk-4.1-0, libgtk-3-0");
  });

  test.if(process.platform === "linux")("a .deb describes the package where tauri's bundler reads it", () => {
    // Given: the manifest's `description`, which tauri's bundler puts in the control file —
    // tauri.conf.json carries none.
    const binary = aDesktopBinary(PRODUCTION);
    const manifest = readFileSync(join(ROOT, "packages/tddy-desktop/src-tauri/Cargo.toml"), "utf8");
    const description = /^description = "(.*)"$/m.exec(manifest)![1];

    // When
    const result = bundle(binary, "deb");

    // Then
    expect(result.status).toBe(0);
    const [deb] = readdirSync(join(result.out, "deb")).filter((name) => name.endsWith(".deb"));
    const fields = spawnSync("dpkg-deb", ["-f", join(result.out, "deb", deb)], { encoding: "utf8" }).stdout;
    expect(fields).toContain(`Description: ${description}`);
    expect(fields).not.toMatch(/^Section:/m);
  });

  test("the .app's Info.plist says what tauri's bundler writes for this configuration", () => {
    // Given
    const binary = aDesktopBinary(PRODUCTION);

    // When
    const result = bundle(binary, "app");

    // Then
    expect(result.status).toBe(0);
    const plist = readFileSync(join(result.out, "macos/Tddy Desktop.app/Contents/Info.plist"), "utf8");
    expect(plist).toContain("<key>CFBundleInfoDictionaryVersion</key><string>6.0</string>");
    expect(plist).toContain("<key>CFBundleDevelopmentRegion</key><string>English</string>");
    expect(plist).toContain("<key>LSMinimumSystemVersion</key><string>10.13</string>");
    expect(plist).toContain("<key>CFBundleIdentifier</key><string>dev.tddy.desktop</string>");
  });

  test("a failed download stops the AppImage before anything is assembled", () => {
    // Given: a curl that downloads nothing.
    const binary = aDesktopBinary(PRODUCTION);

    // When
    const result = bundle(binary, "appimage", { curl: "exit 1" });

    // Then
    expect(result.status).toBe(1);
    expect(result.stderr).toContain("download failed");
    expect(existsSync(join(result.out, "appimage"))).toBe(false);
  });

  test("a downloaded tool that does not match its checksum is never used", () => {
    // Given: a curl that serves something, and it is not what the script pinned.
    const binary = aDesktopBinary(PRODUCTION);

    // When
    const result = bundle(binary, "appimage", { curl: "echo not-linuxdeploy" });

    // Then
    expect(result.status).toBe(1);
    expect(result.stderr).toContain("sha256");
    expect(existsSync(join(result.out, ".tools/linuxdeploy-x86_64.AppImage"))).toBe(false);
  });

  test("bundling starts no Rust build", () => {
    // When
    const result = bundle(aDesktopBinary(PRODUCTION), "deb");

    // Then
    expect(result.status).toBe(0);
    expect(result.startedCargo).toBe(false);
  });

  test("a development binary is refused: its window would be blank", () => {
    // When
    const result = bundle(aDesktopBinary(DEVELOPMENT), "deb");

    // Then
    expect(result.status).toBe(1);
    expect(result.stderr).toContain("development");
    expect(existsSync(result.out)).toBe(false);
  });

  test("a bundle kind nobody defined is refused", () => {
    // When
    const result = bundle(aDesktopBinary(PRODUCTION), "msi");

    // Then
    expect(result.status).toBe(2);
    expect(result.stderr).toContain("msi");
  });
});

