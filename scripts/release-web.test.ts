import { describe, expect, test } from "bun:test";
import { spawnSync } from "node:child_process";
import { chmodSync, cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { dirname, join } from "node:path";

/**
 * `./release` builds the tddy-web bundle alongside the release binaries, so
 * `./install --systemd` finds `packages/tddy-web/dist` without a separate web
 * build. `./release --headless` (and `./install --systemd --build --headless`)
 * skip the bundle; `--desktop` still builds it exactly once, before the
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
    "scripts/bazel-web-dist.sh",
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
      'elif [ "$command" = cquery ]; then',
      '  case "$*" in *--output=files*) path_for "${@: -1}" ;; *)',
      '    for a in "$@"; do case "$a" in set\\(*)',
      '      inner="${a#set(}"; inner="${inner%)}"',
      '      for label in $inner; do printf \'@@%s\\t%s\\n\' "$label" "$(path_for "$label")"; done ;; esac; done ;; esac',
      'elif [ "$command" = info ]; then printf \'%s\\n\' "$execroot"; fi',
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
    expect(result.calls.filter((call) => call.split(" ").includes("build") && call.includes(WEB_TARGET))).toHaveLength(1);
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

  test("--desktop builds the bundle once, before the application that embeds it", () => {
    // Given the release script without its comments
    const code = codeOf("release");

    // Then: one bundle build, ahead of the desktop set's build
    expect(code.split("scripts/bazel-web-dist.sh").length - 1).toBe(1);
    expect(code.indexOf("scripts/bazel-web-dist.sh")).toBeLessThan(code.indexOf("--set desktop"));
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
