import { describe, expect, test } from "bun:test";
import { spawnSync } from "node:child_process";
import { chmodSync, cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";

/**
 * `./release` builds the tddy-web bundle alongside the release binaries, so
 * `./install --systemd` finds `packages/tddy-web/dist` without a separate web
 * build. `./release --headless` (and `./install --systemd --build --headless`)
 * skip the bundle; `--desktop` builds it in the same single Bazel build as the
 * application that embeds it.
 */

const ROOT = join(import.meta.dir, "..");
const WEB_TARGET = "//packages/tddy-web:dist";
const codeOf = (path: string) => readFileSync(join(ROOT, path), "utf8").replace(/^\s*#.*$/gm, "");

/** A checkout holding only what `./release` runs, plus a Bazel that "builds" each label it is asked for. */
function aReleaseCheckout() {
  const root = mkdtempSync(join(tmpdir(), "release-web-"));
  for (const file of [
    "release",
    "snapshot-mode",
    ".bazelversion",
    "scripts/bazel-run.sh",
    "scripts/bazel-bins.sh",
    "scripts/bazel-stage-lib.sh",
    "bazel/binaries.tsv",
  ]) {
    mkdirSync(join(root, dirname(file)), { recursive: true });
    cpSync(join(ROOT, file), join(root, file));
  }
  const execroot = join(root, "execroot");
  const log = join(root, "bazel-calls");
  mkdirSync(execroot, { recursive: true });
  const bazel = join(root, "fake-bazel");
  writeFileSync(
    bazel,
    [
      "#!/bin/bash",
      `execroot=${JSON.stringify(execroot)}`,
      `log=${JSON.stringify(log)}`,
      `{ for a in "$@"; do printf '%s ' "$a"; done; printf '\\n'; } >> "$log"`,
      'command=""; for a in "$@"; do case "$a" in --*) ;; *) command="$a"; break ;; esac; done',
      "path_for() { local label=\"${1#@@}\"; label=\"${label#//}\"; printf 'bazel-out/k8-opt/bin/%s' \"${label//://}\"; }",
      'if [ "$command" = build ]; then',
      '  for a in "$@"; do case "$a" in //*)',
      '    p="$(path_for "$a")"',
      `    if [ "$a" = "${WEB_TARGET}" ]; then mkdir -p "$execroot/$p"; printf '<html></html>' > "$execroot/$p/index.html";`,
      '    else mkdir -p "$execroot/$(dirname "$p")"; printf \'%s\' "$a" > "$execroot/$p"; chmod +x "$execroot/$p"; fi ;; esac; done',
      '  for a in "$@"; do case "$a" in //*) printf \'Target %s up-to-date:\\n  %s/%s\\n\' "$a" "$execroot" "$(path_for "$a")" ;; esac; done',
      'fi',
      "",
    ].join("\n"),
  );
  chmodSync(bazel, 0o755);

  const run = (args: string[]) => {
    const result = spawnSync("bash", [join(root, "release"), ...args], {
      cwd: root,
      env: { PATH: process.env.PATH, HOME: process.env.HOME, TDDY_BAZEL: bazel },
      encoding: "utf8",
    });
    const calls = existsSync(log) ? readFileSync(log, "utf8").split("\n").filter(Boolean) : [];
    return { ...result, calls, root };
  };
  return { root, run };
}

describe("./release and the web bundle", () => {
  test("builds the bundle into packages/tddy-web/dist next to the release binaries", () => {
    // Given a fresh checkout
    const { run, root } = aReleaseCheckout();

    // When
    const result = run([]);

    // Then
    expect(result.status).toBe(0);
    expect(readFileSync(join(root, "target/release/tddy-daemon"), "utf8")).toContain("tddy-daemon");
    expect(readFileSync(join(root, "packages/tddy-web/dist/index.html"), "utf8")).toBe("<html></html>");
    // the whole release is one Bazel call, the bundle among its targets
    expect(result.calls).toHaveLength(1);
    expect(result.calls[0]).toContain(WEB_TARGET);
  });

  test("--headless stages the binaries and builds no bundle", () => {
    // Given a fresh checkout
    const { run, root } = aReleaseCheckout();

    // When
    const result = run(["--headless"]);

    // Then
    expect(result.status).toBe(0);
    expect(existsSync(join(root, "target/release/tddy-daemon"))).toBe(true);
    expect(existsSync(join(root, "packages/tddy-web/dist"))).toBe(false);
    expect(result.calls.filter((call) => call.includes(WEB_TARGET))).toEqual([]);
  });

  test("--headless --desktop is refused before Bazel runs, because the application embeds the bundle", () => {
    // Given a fresh checkout
    const { run } = aReleaseCheckout();

    // When
    const result = run(["--headless", "--desktop"]);

    // Then
    expect(result.status).toBe(1);
    expect(result.stderr).toContain("--headless cannot be combined with --desktop");
    expect(result.stderr).toContain("embeds the tddy-web bundle");
    expect(result.calls).toEqual([]);
  });

  test("--desktop adds the application to the same one Bazel build, with no order kept by the script", () => {
    // Given a fresh checkout
    const { run, root } = aReleaseCheckout();

    // When
    const result = run(["--desktop"]);

    // Then: one call holds the binaries, the bundle and the application
    expect(result.calls).toHaveLength(1);
    expect(result.calls[0]).toContain(WEB_TARGET);
    expect(result.calls[0]).toContain("//packages/tddy-desktop/src-tauri:tddy-desktop-production");
    expect(result.calls[0]).toContain("//packages/tddy-daemon:bin-tddy-daemon");
    expect(readFileSync(join(root, "packages/tddy-web/dist/index.html"), "utf8")).toBe("<html></html>");
    expect(existsSync(join(root, "target/release/tddy-desktop"))).toBe(true);
  });

  test("--headless is one Bazel call too", () => {
    // Given a fresh checkout
    const { run } = aReleaseCheckout();

    // When
    const result = run(["--headless"]);

    // Then
    expect(result.calls).toHaveLength(1);
  });

  test("--installers without --desktop is refused before Bazel runs", () => {
    // Given a fresh checkout
    const { run } = aReleaseCheckout();

    // When
    const result = run(["--installers"]);

    // Then
    expect(result.status).toBe(1);
    expect(result.stderr).toContain("--installers requires --desktop");
    expect(result.calls).toEqual([]);
  });

  test("the script keeps no build order and calls the staging script once", () => {
    // Given the release script without its comments
    const code = codeOf("release");

    // Then
    expect(code).not.toContain("bazel-web-dist.sh");
    expect(code.split("scripts/bazel-bins.sh").length - 1).toBe(1);
  });
});

describe("the callers that build through ./release", () => {
  test("./install --systemd --build forwards --headless to ./release, and otherwise lets it build the bundle", () => {
    expect(codeOf("install")).toContain('release" --headless');
    expect(codeOf("install")).toContain("want_headless");
  });

  test("publish.sh --build takes the bundle from ./release instead of staging it again", () => {
    expect(codeOf("publish.sh")).not.toContain("scripts/bazel-web-dist.sh");
  });

  test("./snapshot-mode build-local builds only the snapshot binaries, with --headless", () => {
    expect(codeOf("snapshot-mode")).toContain("./release --headless");
  });
});
